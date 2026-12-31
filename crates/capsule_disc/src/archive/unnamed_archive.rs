use super::afs_table::AfsTable;
use super::{AfsArchiveError, AfsEntry};
use crate::image::DiscImage;

/// Separates the name of the archive from the number of the file.
const SEPARATOR: char = '/';

/// An archive that does not name its files, such as the one of the music.
///
/// A file is called like the archive, followed by its number, such as `music.afs/12`.
#[derive(Debug)]
pub struct UnnamedArchive {
    name: String,
    entries: Vec<AfsEntry>,
}

impl UnnamedArchive {
    /// Reads the table of the archive called `name` on `image`.
    ///
    /// # Errors
    /// Fails when the file is missing, unreadable or not an archive.
    pub fn open(image: &DiscImage, name: &str) -> Result<Self, AfsArchiveError> {
        let table = AfsTable::read(image, name)?;
        Ok(Self::new(name, &table))
    }

    fn new(name: &str, table: &AfsTable) -> Self {
        let files = table.ranges.iter().enumerate();
        let entries = files.map(|(number, (offset, size))| AfsEntry {
            name: format!("{name}{SEPARATOR}{number}"),
            offset: table.start + offset,
            size: *size,
        });
        Self {
            name: name.to_owned(),
            entries: entries.collect(),
        }
    }

    /// Every file in the archive, in archive order.
    #[must_use]
    pub fn entries(&self) -> &[AfsEntry] {
        &self.entries
    }

    /// Finds a file by name, ignoring case.
    #[must_use]
    pub fn entry(&self, name: &str) -> Option<&AfsEntry> {
        let (archive, number) = name.rsplit_once(SEPARATOR)?;
        if !archive.eq_ignore_ascii_case(&self.name) {
            return None;
        }
        self.entries.get(number.parse::<usize>().ok()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_files_are_found_by_number() {
        let table = AfsTable {
            start: 0x1000,
            ranges: vec![(0x800, 7), (0x1000, 9)],
        };
        let archive = UnnamedArchive::new("Music.afs", &table);
        let entry = archive.entry("music.afs/1").expect("the archive has two files");
        assert_eq!((entry.offset, entry.size), (0x2000, 9));
        assert_eq!(archive.entries()[1].name, "Music.afs/1");
        for name in ["music.afs/2", "music.afs", "voice.afs/1", "music.afs/one"] {
            assert_eq!(archive.entry(name), None, "{name}");
        }
    }
}
