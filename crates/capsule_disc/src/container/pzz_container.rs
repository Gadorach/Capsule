use std::borrow::Cow;

use super::{PzzContainerError, decompress};
use crate::bytes::ByteView;

const SECTOR_SIZE: usize = 0x800;
const TABLE_ENTRY_SIZE: usize = 4;
const COMPRESSED_FLAG: u32 = 0x4000_0000;
const SECTOR_COUNT_MASK: u32 = 0x3fff_ffff;

/// One nonempty member, with its location relative to the start of the PZZ.
#[derive(Debug, Clone, Copy)]
pub struct PzzEntry {
    /// Offset in bytes.
    pub offset: usize,
    /// Stored size in bytes, including sector padding.
    pub size: usize,
    /// Whether to expand the stored bytes before decoding the file.
    pub compressed: bool,
}

/// The first sector describes every member. Keep this small index when
/// repeatedly reading individual models and animations from a disc.
#[derive(Debug, Clone)]
pub struct PzzDirectory(Vec<PzzEntry>);

impl PzzDirectory {
    /// Bytes needed to read the complete table.
    pub const SIZE: usize = SECTOR_SIZE;

    /// Validate the table against the size of the whole container.
    ///
    /// # Errors
    /// Rejects truncated headers, overflowing offsets and mismatched lengths.
    pub fn parse(header: &[u8], available: usize) -> Result<Self, PzzContainerError> {
        let invalid = PzzContainerError::NotAContainer { available };
        let view = ByteView::new(header.get(..SECTOR_SIZE).ok_or_else(|| invalid.clone())?);
        let slots = read_slots(view).ok_or_else(|| invalid.clone())?;
        if slots.last().map(|s| s.offset + s.size) != Some(available) {
            return Err(invalid);
        }
        Ok(Self(slots))
    }

    /// The stored range of one member.
    ///
    /// # Errors
    /// Fails when the member is absent or empty.
    pub fn entry(&self, index: usize) -> Result<PzzEntry, PzzContainerError> {
        self.0
            .get(index)
            .copied()
            .filter(|slot| slot.size != 0)
            .ok_or(PzzContainerError::MissingFile { index })
    }
}

/// A container and the position of each of its files.
#[derive(Debug, Clone)]
pub struct PzzContainer {
    data: Vec<u8>,
    directory: PzzDirectory,
}

impl PzzContainer {
    /// Reads the table at the head of `data`.
    ///
    /// # Errors
    /// Fails when the table does not describe exactly the data that follows it.
    pub fn parse(data: Vec<u8>) -> Result<Self, PzzContainerError> {
        let directory = PzzDirectory::parse(&data, data.len())?;
        Ok(Self { data, directory })
    }

    /// Number of positions in the container, empty ones included.
    #[must_use]
    pub fn len(&self) -> usize {
        self.directory.0.len()
    }

    /// Whether the container has no position at all.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.directory.0.is_empty()
    }

    /// Whether the position holds a file.
    #[must_use]
    pub fn contains(&self, index: usize) -> bool {
        self.directory.entry(index).is_ok()
    }

    /// Returns the file at `index`, expanded if it was compressed.
    ///
    /// # Errors
    /// Fails when the position is empty or the file is damaged.
    pub fn file(&self, index: usize) -> Result<Cow<'_, [u8]>, PzzContainerError> {
        let slot = self.directory.entry(index)?;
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

fn read_slots(view: ByteView) -> Option<Vec<PzzEntry>> {
    let count = view.size(0).ok()?;
    if count == 0 || count >= SECTOR_SIZE / TABLE_ENTRY_SIZE {
        return None;
    }
    let mut offset = SECTOR_SIZE;
    let mut slots = Vec::with_capacity(count);
    for index in 0..count {
        let word = view.u32((index + 1) * TABLE_ENTRY_SIZE).ok()?;
        let size = ((word & SECTOR_COUNT_MASK) as usize).checked_mul(SECTOR_SIZE)?;
        slots.push(PzzEntry {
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
    fn only_the_header_and_requested_sectors_are_needed() {
        let data = container(&[4, 2, 0, COMPRESSED_FLAG | 3, 1], 6);
        let table = PzzDirectory::parse(&data[..SECTOR_SIZE], data.len()).unwrap();
        let entry = table.entry(2).unwrap();
        assert!(entry.compressed);
        assert_eq!((entry.offset, entry.size), (3 * SECTOR_SIZE, 3 * SECTOR_SIZE));
        assert_eq!(table.entry(3).unwrap().offset, 6 * SECTOR_SIZE);
        assert!(table.entry(1).is_err());
        assert!(table.entry(4).is_err());
        assert!(PzzDirectory::parse(&data[..20], data.len()).is_err());
        assert!(PzzDirectory::parse(&data, data.len() - 1).is_err());
        assert!(PzzContainer::parse(container(&[u32::MAX], 0)).is_err());
    }

    #[test]
    fn a_table_that_does_not_fit_the_data_is_rejected() {
        assert!(PzzContainer::parse(container(&[1, 5], 2)).is_err());
        assert!(PzzContainer::parse(vec![0; 16]).is_err());
    }
}
