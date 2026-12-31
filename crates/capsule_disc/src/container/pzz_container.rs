use std::borrow::Cow;

use super::{PzzContainerError, decompress};
use crate::bytes::ByteView;

const SECTOR_SIZE: usize = 0x800;
const TABLE_ENTRY_SIZE: usize = 4;
const COMPRESSED_FLAG: u32 = 0x4000_0000;
const SECTOR_COUNT_MASK: u32 = 0x3fff_ffff;

#[derive(Debug, Clone, Copy)]
struct Slot {
    offset: usize,
    size: usize,
    compressed: bool,
}

/// A container and the position of each of its files.
#[derive(Debug, Clone)]
pub struct PzzContainer {
    data: Vec<u8>,
    slots: Vec<Slot>,
}

impl PzzContainer {
    /// Reads the table at the head of `data`.
    ///
    /// # Errors
    /// Fails when the table does not describe exactly the data that follows it.
    pub fn parse(data: Vec<u8>) -> Result<Self, PzzContainerError> {
        let not_a_container = PzzContainerError::NotAContainer {
            available: data.len(),
        };
        let Some(slots) = read_slots(ByteView::new(&data)) else {
            return Err(not_a_container);
        };
        let end = slots.last().map_or(0, |slot| slot.offset + slot.size);
        if end != data.len() {
            return Err(not_a_container);
        }
        Ok(Self { data, slots })
    }

    /// Number of positions in the container, empty ones included.
    #[must_use]
    pub fn len(&self) -> usize {
        self.slots.len()
    }

    /// Whether the container has no position at all.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    /// Whether the position holds a file.
    #[must_use]
    pub fn contains(&self, index: usize) -> bool {
        self.slots.get(index).is_some_and(|slot| slot.size != 0)
    }

    /// Returns the file at `index`, expanded if it was compressed.
    ///
    /// # Errors
    /// Fails when the position is empty or the file is damaged.
    pub fn file(&self, index: usize) -> Result<Cow<'_, [u8]>, PzzContainerError> {
        let slot = self
            .slots
            .get(index)
            .filter(|slot| slot.size != 0)
            .ok_or(PzzContainerError::MissingFile { index })?;
        let stored = ByteView::new(&self.data)
            .slice(slot.offset, slot.size)
            .map_err(|source| PzzContainerError::FileOutOfBounds { index, source })?;
        if slot.compressed {
            decompress(stored)
                .map(Cow::Owned)
                .map_err(|source| PzzContainerError::Compression { index, source })
        } else {
            Ok(Cow::Borrowed(stored))
        }
    }
}

fn read_slots(view: ByteView) -> Option<Vec<Slot>> {
    let count = view.size(0).ok()?;
    if count == 0 || (count + 1) * TABLE_ENTRY_SIZE > SECTOR_SIZE {
        return None;
    }
    let mut offset = SECTOR_SIZE;
    let mut slots = Vec::with_capacity(count);
    for index in 0..count {
        let word = view.u32((index + 1) * TABLE_ENTRY_SIZE).ok()?;
        let size = ((word & SECTOR_COUNT_MASK) as usize).checked_mul(SECTOR_SIZE)?;
        slots.push(Slot {
            offset,
            size,
            compressed: word & COMPRESSED_FLAG != 0,
        });
        offset = offset.checked_add(size)?;
    }
    Some(slots)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn container(words: &[u32], sectors: usize) -> Vec<u8> {
        let mut data: Vec<u8> = words.iter().flat_map(|word| word.to_be_bytes()).collect();
        data.resize(SECTOR_SIZE * (1 + sectors), 0);
        data
    }

    #[test]
    fn stored_files_are_returned_as_they_are() {
        let mut data = container(&[3, 1, 0, 1], 2);
        data[SECTOR_SIZE * 2] = 7;
        let container = PzzContainer::parse(data).expect("valid container");
        assert_eq!(container.len(), 3);
        assert!(!container.contains(1));
        assert_eq!(container.file(2).expect("stored file")[0], 7);
        assert_eq!(
            container.file(1),
            Err(PzzContainerError::MissingFile { index: 1 })
        );
    }

    #[test]
    fn a_table_that_does_not_fit_the_data_is_rejected() {
        assert!(PzzContainer::parse(container(&[1, 5], 2)).is_err());
        assert!(PzzContainer::parse(vec![0; 16]).is_err());
    }
}
