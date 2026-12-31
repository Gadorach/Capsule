use super::AfsArchiveError;
use crate::bytes::{ByteView, OutOfBounds};
use crate::image::{DiscImage, DiscImageError};

const MAGIC: &[u8] = b"AFS\0";
const HEADER_SIZE: usize = 8;
const COUNT_FIELD: usize = 4;
const TABLE_ENTRY_SIZE: usize = 8;
const TABLE_ENTRY_SIZE_FIELD: usize = 4;

/// Where the files of an archive are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct AfsTable {
    /// Position of the archive in the disc image.
    pub(super) start: u64,
    /// Position in the archive and size of each file.
    pub(super) ranges: Vec<(u64, u64)>,
}

impl AfsTable {
    /// Reads the table of the archive called `name`.
    pub(super) fn read(image: &DiscImage, name: &str) -> Result<Self, AfsArchiveError> {
        let image_error = |source: DiscImageError| AfsArchiveError::Image {
            name: name.to_owned(),
            source,
        };
        let table_error = |source: OutOfBounds| AfsArchiveError::DamagedTable {
            name: name.to_owned(),
            source,
        };

        let start = image.file(name).map_err(image_error)?.offset;
        let header_bytes = image.read(start, HEADER_SIZE as u64).map_err(image_error)?;
        let header = ByteView::new(&header_bytes);
        if header.slice(0, MAGIC.len()).map_err(table_error)? != MAGIC {
            return Err(AfsArchiveError::NotAnArchive {
                name: name.to_owned(),
            });
        }
        let count = header.u32_little_endian(COUNT_FIELD).map_err(table_error)? as usize;
        let table_size = (count * TABLE_ENTRY_SIZE) as u64;
        let table = image
            .read(start + HEADER_SIZE as u64, table_size)
            .map_err(image_error)?;
        let ranges = read_ranges(ByteView::new(&table), count).map_err(table_error)?;
        Ok(Self { start, ranges })
    }
}

fn read_ranges(table: ByteView, count: usize) -> Result<Vec<(u64, u64)>, OutOfBounds> {
    (0..count)
        .map(|index| {
            let entry = index * TABLE_ENTRY_SIZE;
            let offset = table.u32_little_endian(entry)?;
            let size = table.u32_little_endian(entry + TABLE_ENTRY_SIZE_FIELD)?;
            Ok((u64::from(offset), u64::from(size)))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges_are_little_endian() {
        let table = [0x00, 0x08, 0, 0, 0x10, 0, 0, 0];
        assert_eq!(read_ranges(ByteView::new(&table), 1), Ok(vec![(0x800, 0x10)]));
    }
}
