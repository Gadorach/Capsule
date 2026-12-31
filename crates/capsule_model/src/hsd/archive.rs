use std::collections::HashSet;

use capsule_disc::bytes::{ByteView, OutOfBounds};

use super::PublicSymbol;
use crate::DecodeError;

pub(super) const HEADER_SIZE: usize = 0x20;
pub(super) const DATA_SIZE_FIELD: usize = 0x04;
pub(super) const RELOCATION_COUNT_FIELD: usize = 0x08;
pub(super) const PUBLIC_COUNT_FIELD: usize = 0x0c;
const EXTERNAL_COUNT_FIELD: usize = 0x10;
const RELOCATION_SIZE: usize = 4;
const SYMBOL_SIZE: usize = 8;
const SYMBOL_NAME_FIELD: usize = 4;
pub(super) const POINTER_SIZE: usize = 4;
/// Files taken from a container are padded to this size.
const SECTOR_SIZE: usize = 0x800;

/// A model archive: a block of structures whose pointers are listed apart.
#[derive(Debug, Clone)]
pub struct Archive<'a> {
    data: ByteView<'a>,
    pointers: HashSet<usize>,
    symbols: Vec<PublicSymbol>,
    wrapper: ByteView<'a>,
}

impl<'a> Archive<'a> {
    /// Reads a file that is nothing but an archive.
    pub(crate) fn whole(file: &'a [u8]) -> Result<Self, DecodeError> {
        Self::parse(file).map_err(DecodeError::UnknownFormat)
    }

    /// Reads the tables of the archive stored in `file`.
    ///
    /// Borg models are preceded by a small wrapper whose first word gives its size.
    ///
    /// # Errors
    /// Fails when the tables do not fit in the file.
    pub fn parse(file: &'a [u8]) -> Result<Self, OutOfBounds> {
        let view = ByteView::new(file);
        let wrapper_size = wrapper_size(view)?;
        let archive = ByteView::new(view.slice(wrapper_size, file.len().saturating_sub(wrapper_size))?);
        let data_size = archive.size(DATA_SIZE_FIELD)?;
        let relocation_count = archive.size(RELOCATION_COUNT_FIELD)?;
        let public_count = archive.size(PUBLIC_COUNT_FIELD)?;
        let external_count = archive.size(EXTERNAL_COUNT_FIELD)?;

        let data = archive.slice(HEADER_SIZE, data_size)?;
        let relocations_offset = HEADER_SIZE + data_size;
        let relocations = ByteView::new(archive.slice(
            relocations_offset,
            relocation_count.saturating_mul(RELOCATION_SIZE),
        )?);
        let publics_offset = relocations_offset + relocations.len();
        let publics = ByteView::new(archive.slice(publics_offset, public_count.saturating_mul(SYMBOL_SIZE))?);
        let names_offset = publics_offset + publics.len() + external_count.saturating_mul(SYMBOL_SIZE);

        let pointers = (0..relocation_count)
            .map(|index| relocations.size(index * RELOCATION_SIZE))
            .collect::<Result<_, _>>()?;
        let symbols = (0..public_count)
            .map(|index| {
                let symbol = index * SYMBOL_SIZE;
                let name_offset = publics.size(symbol + SYMBOL_NAME_FIELD)?;
                let name = archive.terminated(names_offset.saturating_add(name_offset))?;
                Ok(PublicSymbol {
                    name: String::from_utf8_lossy(name).into_owned(),
                    offset: publics.size(symbol)?,
                })
            })
            .collect::<Result<_, OutOfBounds>>()?;
        Ok(Self {
            data: ByteView::new(data),
            pointers,
            symbols,
            wrapper: ByteView::new(view.slice(0, wrapper_size)?),
        })
    }

    /// The block of structures.
    #[must_use]
    pub const fn data(&self) -> ByteView<'a> {
        self.data
    }

    /// The wrapper placed before a borg's model, empty for other archives.
    #[must_use]
    pub const fn wrapper(&self) -> ByteView<'a> {
        self.wrapper
    }

    /// Entry points of the archive.
    #[must_use]
    pub fn symbols(&self) -> &[PublicSymbol] {
        &self.symbols
    }

    /// Position the pointer at `offset` leads to, or `None` when that word is not a pointer.
    #[must_use]
    pub fn pointer(&self, offset: usize) -> Option<usize> {
        if self.pointers.contains(&offset) {
            self.data.size(offset).ok()
        } else {
            None
        }
    }

    /// Positions listed in the null-terminated pointer array at `offset`.
    pub fn pointer_array(&self, offset: usize) -> impl Iterator<Item = usize> + '_ {
        (0..).map_while(move |index| self.pointer(offset + index * POINTER_SIZE))
    }
}

fn wrapper_size(view: ByteView) -> Result<usize, OutOfBounds> {
    let head = view.size(0)?;
    let starts_with_its_own_size = view
        .len()
        .checked_sub(head)
        .is_some_and(|rest| rest < SECTOR_SIZE);
    Ok(if starts_with_its_own_size { 0 } else { head })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hsd::tests_support::build;

    #[test]
    fn only_listed_words_are_pointers() {
        let data: Vec<u8> = [4_u32, 4].iter().flat_map(|word| word.to_be_bytes()).collect();
        let file = build(&data, &[0], &[("scene_data", 4)]);
        let archive = Archive::parse(&file).expect("valid archive");
        assert_eq!(archive.pointer(0), Some(4));
        assert_eq!(archive.pointer(4), None);
        assert_eq!(
            archive.symbols(),
            [PublicSymbol {
                name: "scene_data".into(),
                offset: 4
            }]
        );
        assert_eq!(archive.pointer_array(0).collect::<Vec<_>>(), [4]);
    }

    #[test]
    fn a_wrapper_is_skipped() {
        let mut file = vec![0; SECTOR_SIZE];
        file[..4].copy_from_slice(&(SECTOR_SIZE as u32).to_be_bytes());
        file.extend(build(&[0; 4], &[], &[]));
        file.resize(file.len() + SECTOR_SIZE, 0);
        let archive = Archive::parse(&file).expect("valid archive");
        assert_eq!(archive.wrapper().len(), SECTOR_SIZE);
        assert_eq!(archive.data().len(), 4);
    }

    #[test]
    fn tables_that_overrun_are_errors() {
        let mut file = build(&[0; 4], &[], &[]);
        file[DATA_SIZE_FIELD..][..4].copy_from_slice(&0x7fff_ffff_u32.to_be_bytes());
        assert!(Archive::parse(&file).is_err());
    }
}
