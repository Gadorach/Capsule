use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use super::format::{ImageReader, Storage};
use super::{DiscFile, DiscImageError};
use crate::bytes::ByteView;

const HEADER_SIZE: usize = 0x440;
const GAME_ID_LENGTH: usize = 6;
const MAGIC_OFFSET: usize = 0x1c;
const MAGIC: u32 = 0xc233_9f3d;
const EXECUTABLE_OFFSET_FIELD: usize = 0x420;
const FILE_TABLE_OFFSET_FIELD: usize = 0x424;
const FILE_TABLE_SIZE_FIELD: usize = 0x428;

const FILE_ENTRY_SIZE: usize = 12;
const FILE_ENTRY_NAME_MASK: u32 = 0x00ff_ffff;
const FILE_ENTRY_KIND_SHIFT: u32 = 24;
const FILE_ENTRY_OFFSET_FIELD: usize = 4;
const FILE_ENTRY_SIZE_FIELD: usize = 8;

/// The player's own disc image, opened for reading only.
#[derive(Debug)]
pub struct DiscImage {
    path: PathBuf,
    content: Mutex<ImageReader>,
    game_id: String,
    executable_offset: u64,
    files: Vec<DiscFile>,
}

impl DiscImage {
    /// Opens an image, whatever its format is, and reads its file table.
    ///
    /// # Errors
    /// Fails when the file cannot be read, is not a GameCube disc or lacks a part of the disc.
    pub fn open(path: &Path) -> Result<Self, DiscImageError> {
        let file = File::open(path).map_err(|source| DiscImageError::Open {
            path: path.to_owned(),
            source,
        })?;
        Self::read_from(Box::new(file), path)
    }

    fn read_from(storage: Box<dyn Storage>, path: &Path) -> Result<Self, DiscImageError> {
        let foreign = || DiscImageError::NotAGameCubeDisc {
            path: path.to_owned(),
        };
        // A file too short to have a header is another kind of file.
        let or_foreign = |error| match error {
            DiscImageError::Read { .. } => foreign(),
            error => error,
        };
        let mut content = ImageReader::open(storage).map_err(or_foreign)?;
        let header_bytes = content.read(0, HEADER_SIZE as u64).map_err(or_foreign)?;
        let header = ByteView::new(&header_bytes);
        if header.u32(MAGIC_OFFSET)? != MAGIC {
            return Err(foreign());
        }
        let game_id = String::from_utf8_lossy(header.slice(0, GAME_ID_LENGTH)?).into_owned();
        let table_offset = u64::from(header.u32(FILE_TABLE_OFFSET_FIELD)?);
        let table_size = u64::from(header.u32(FILE_TABLE_SIZE_FIELD)?);
        let table = content.read(table_offset, table_size)?;
        let files = read_file_table(ByteView::new(&table))?;
        if let Some(size) = content.size()? {
            check_files(&files, size)?;
        }
        Ok(Self {
            path: path.to_owned(),
            files,
            content: Mutex::new(content),
            game_id,
            executable_offset: u64::from(header.u32(EXECUTABLE_OFFSET_FIELD)?),
        })
    }

    /// Path the image was opened from.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Six-character identifier of the game and its region.
    #[must_use]
    pub fn game_id(&self) -> &str {
        &self.game_id
    }

    /// Position of the executable in the image.
    #[must_use]
    pub const fn executable_offset(&self) -> u64 {
        self.executable_offset
    }

    /// Every file on the disc.
    #[must_use]
    pub fn files(&self) -> &[DiscFile] {
        &self.files
    }

    /// Finds a file by name.
    ///
    /// # Errors
    /// Fails when the disc has no such file.
    pub fn file(&self, name: &str) -> Result<&DiscFile, DiscImageError> {
        self.files
            .iter()
            .find(|file| file.name.eq_ignore_ascii_case(name))
            .ok_or_else(|| DiscImageError::MissingFile {
                name: name.to_owned(),
            })
    }

    /// Reads `size` bytes starting at `offset`.
    ///
    /// # Errors
    /// Fails when the image cannot provide them.
    pub fn read(&self, offset: u64, size: u64) -> Result<Vec<u8>, DiscImageError> {
        let mut content = self.content.lock().unwrap_or_else(PoisonError::into_inner);
        content.read(offset, size)
    }
}

/// Checks that an image of `size` bytes has every file whole.
fn check_files(files: &[DiscFile], size: u64) -> Result<(), DiscImageError> {
    let cut = files
        .iter()
        .find(|file| file.offset.saturating_add(file.size) > size);
    cut.map_or(Ok(()), |file| {
        Err(DiscImageError::IncompleteFile {
            name: file.name.clone(),
            size,
        })
    })
}

/// Folders only group entries, so walking the flat table and skipping them yields every file.
fn read_file_table(table: ByteView) -> Result<Vec<DiscFile>, DiscImageError> {
    let entry_count = table.size(FILE_ENTRY_SIZE_FIELD)?;
    let names_offset = entry_count.saturating_mul(FILE_ENTRY_SIZE);
    let mut files = Vec::new();
    for index in 1..entry_count {
        let entry = index * FILE_ENTRY_SIZE;
        let kind_and_name = table.u32(entry)?;
        if kind_and_name >> FILE_ENTRY_KIND_SHIFT != 0 {
            continue;
        }
        let name_offset = names_offset + (kind_and_name & FILE_ENTRY_NAME_MASK) as usize;
        files.push(DiscFile {
            name: String::from_utf8_lossy(table.terminated(name_offset)?).into_owned(),
            offset: u64::from(table.u32(entry + FILE_ENTRY_OFFSET_FIELD)?),
            size: u64::from(table.u32(entry + FILE_ENTRY_SIZE_FIELD)?),
        });
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;

    fn entry(is_folder: bool, name_offset: u32, offset: u32, size: u32) -> Vec<u8> {
        let kind = u32::from(is_folder) << FILE_ENTRY_KIND_SHIFT;
        [kind | name_offset, offset, size]
            .iter()
            .flat_map(|word| word.to_be_bytes())
            .collect()
    }

    #[test]
    fn files_inside_folders_are_listed() {
        let mut table = entry(true, 0, 0, 4);
        table.extend(entry(false, 0, 0x1000, 0x20));
        table.extend(entry(true, 6, 0, 4));
        table.extend(entry(false, 13, 0x2000, 0x40));
        table.extend(b"a.afs\0folder\0b.bnr\0");
        let files = read_file_table(ByteView::new(&table)).expect("valid table");
        assert_eq!(
            files,
            [
                DiscFile {
                    name: "a.afs".into(),
                    offset: 0x1000,
                    size: 0x20
                },
                DiscFile {
                    name: "b.bnr".into(),
                    offset: 0x2000,
                    size: 0x40
                },
            ]
        );
    }

    #[test]
    fn a_table_that_overruns_is_rejected() {
        let table = entry(true, 0, 0, 900);
        assert!(matches!(
            read_file_table(ByteView::new(&table)),
            Err(DiscImageError::DamagedFileTable(_))
        ));
    }

    fn image(content: Vec<u8>) -> Result<DiscImage, DiscImageError> {
        DiscImage::read_from(Box::new(Cursor::new(content)), Path::new("disc.iso"))
    }

    /// A disc with a single file.
    fn disc() -> Vec<u8> {
        let mut table = entry(true, 0, 0, 2);
        table.extend(entry(false, 0, 0x500, 4));
        table.extend(b"a.bin\0");
        let mut disc = vec![0; 0x504];
        disc[..GAME_ID_LENGTH].copy_from_slice(b"GAME01");
        for (field, word) in [
            (MAGIC_OFFSET, MAGIC),
            (FILE_TABLE_OFFSET_FIELD, 0x440),
            (FILE_TABLE_SIZE_FIELD, table.len() as u32),
        ] {
            disc[field..field + 4].copy_from_slice(&word.to_be_bytes());
        }
        disc[0x440..0x440 + table.len()].copy_from_slice(&table);
        disc[0x500..].copy_from_slice(b"file");
        disc
    }

    #[test]
    fn a_whole_disc_gives_its_files() {
        let image = image(disc()).expect("a disc");
        assert_eq!(image.game_id(), "GAME01");
        let file = image.file("A.BIN").expect("a file");
        assert_eq!(image.read(file.offset, file.size).expect("its content"), b"file");
    }

    #[test]
    fn a_matching_disc_id_does_not_hide_a_changed_executable() {
        use crate::executable::{DolExecutable, DolExecutableError};

        let mut bytes = disc();
        let start = bytes.len();
        bytes[EXECUTABLE_OFFSET_FIELD..EXECUTABLE_OFFSET_FIELD + 4]
            .copy_from_slice(&(start as u32).to_be_bytes());
        bytes.resize(start + 0x100, 0);
        bytes[start..start + 4].copy_from_slice(&0x100_u32.to_be_bytes());
        bytes[start + 0x90..start + 0x94].copy_from_slice(&4_u32.to_be_bytes());
        bytes.extend(b"data");
        let expected = "545fe3db8f84eb58cc62032b1a26f6edb0bfe490601d700b404a38aeeedbe20a";
        let open = |bytes| DolExecutable::open_checked(&image(bytes).unwrap(), Some(expected));
        open(bytes.clone()).unwrap();
        for position in [start + 0x48, start + 0x100] {
            let mut changed = bytes.clone();
            changed[position] ^= 1;
            assert!(matches!(
                open(changed),
                Err(DolExecutableError::UnexpectedExecutable)
            ));
        }
    }

    #[test]
    fn a_disc_that_stops_too_early_names_the_file() {
        let mut disc = disc();
        disc.pop();
        let name = match image(disc) {
            Err(DiscImageError::IncompleteFile { name, .. }) => name,
            other => panic!("{other:?}"),
        };
        assert_eq!(name, "a.bin");
    }

    #[test]
    fn another_kind_of_file_is_not_a_disc() {
        for file in [Vec::new(), b"text".to_vec(), vec![0; HEADER_SIZE]] {
            assert!(matches!(
                image(file),
                Err(DiscImageError::NotAGameCubeDisc { .. })
            ));
        }
    }
}
