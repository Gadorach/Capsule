use std::collections::HashMap;

use super::afs_table::AfsTable;
use super::{AfsArchiveError, AfsEntry};
use crate::bytes::{ByteView, OutOfBounds};
use crate::image::{DiscImage, DiscImageError};

const SECTOR_SIZE: u64 = 0x800;
const DIRECTORY_ENTRY_SIZE: usize = 0x30;
const DIRECTORY_NAME_LENGTH: usize = 0x20;

/// An archive on the disc, indexed by file name.
///
/// The regional releases order their archives differently but keep the same names,
/// so a position only has a meaning for the executable of the same disc.
#[derive(Debug)]
pub struct AfsArchive {
    entries: Vec<AfsEntry>,
    positions: HashMap<String, usize>,
}

impl AfsArchive {
    /// Reads the tables of the archive called `name` on `image`.
    ///
    /// # Errors
    /// Fails when the file is missing, unreadable or not an archive.
    pub fn open(image: &DiscImage, name: &str) -> Result<Self, AfsArchiveError> {
        let image_error = |source: DiscImageError| AfsArchiveError::Image {
            name: name.to_owned(),
            source,
        };
        let table_error = |source: OutOfBounds| AfsArchiveError::DamagedTable {
            name: name.to_owned(),
            source,
        };

        let AfsTable { start, ranges } = AfsTable::read(image, name)?;
        let count = ranges.len();
        let directory_offset = ranges
            .iter()
            .map(|(offset, size)| offset + size.next_multiple_of(SECTOR_SIZE))
            .max()
            .unwrap_or(0);
        let directory_size = (count * DIRECTORY_ENTRY_SIZE) as u64;
        let directory = image
            .read(start + directory_offset, directory_size)
            .map_err(image_error)?;
        let names = read_names(ByteView::new(&directory), count).map_err(table_error)?;

        let entries: Vec<_> = names
            .into_iter()
            .zip(ranges)
            .map(|(name, (offset, size))| AfsEntry {
                name,
                offset: start + offset,
                size,
            })
            .collect();
        let positions = entries
            .iter()
            .enumerate()
            .map(|(index, entry)| (normalized(&entry.name), index))
            .collect();
        Ok(Self { entries, positions })
    }

    /// Every file in the archive, in archive order.
    #[must_use]
    pub fn entries(&self) -> &[AfsEntry] {
        &self.entries
    }

    /// Finds a file by name, ignoring case.
    #[must_use]
    pub fn entry(&self, name: &str) -> Option<&AfsEntry> {
        self.positions
            .get(&normalized(name))
            .map(|&index| &self.entries[index])
    }
}

fn normalized(name: &str) -> String {
    name.to_ascii_lowercase()
}

fn read_names(directory: ByteView, count: usize) -> Result<Vec<String>, OutOfBounds> {
    (0..count)
        .map(|index| {
            let record = directory.slice(index * DIRECTORY_ENTRY_SIZE, DIRECTORY_NAME_LENGTH)?;
            let name = ByteView::new(record).terminated(0)?;
            Ok(String::from_utf8_lossy(name).into_owned())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_stop_at_their_terminator() {
        let mut directory = vec![0; DIRECTORY_ENTRY_SIZE];
        directory[..10].copy_from_slice(b"pl0000.pzz");
        assert_eq!(
            read_names(ByteView::new(&directory), 1),
            Ok(vec!["pl0000.pzz".to_owned()])
        );
    }
}
