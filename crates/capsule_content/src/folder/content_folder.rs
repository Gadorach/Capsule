use std::fs::{self, File};
use std::io::{self, Cursor};
use std::path::{MAIN_SEPARATOR_STR, Path, PathBuf};

use walkdir::WalkDir;

use super::{ContentFile, MemoryFolder};

/// A folder of files that the game reads, wherever they are.
///
/// Its files are named by their paths from it, whose folders are parted by `/`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContentFolder {
    /// On the disk.
    Disk(PathBuf),
    /// Only in memory.
    Memory(MemoryFolder),
}

impl ContentFolder {
    /// Where it is, when it is on the disk.
    #[must_use]
    pub fn on_disk(&self) -> Option<&Path> {
        match self {
            Self::Disk(folder) => Some(folder),
            Self::Memory(_) => None,
        }
    }

    /// One of its folders, whether it exists or not.
    #[must_use]
    pub fn join(&self, folder: &str) -> Self {
        match self {
            Self::Disk(path) => Self::Disk(path.join(folder)),
            Self::Memory(files) => Self::Memory(files.join(folder)),
        }
    }

    /// What the messages call one of its files, or the folder itself when nothing is named.
    #[must_use]
    pub fn path_of(&self, file: &str) -> PathBuf {
        match self {
            Self::Disk(folder) if file.is_empty() => folder.clone(),
            Self::Disk(folder) => folder.join(file),
            Self::Memory(files) => files.path_of(file),
        }
    }

    /// Whether it exists.
    #[must_use]
    pub fn exists(&self) -> bool {
        match self {
            Self::Disk(folder) => folder.is_dir(),
            Self::Memory(files) => files.paths().next().is_some(),
        }
    }

    /// Whether it has a file.
    #[must_use]
    pub fn contains(&self, file: &str) -> bool {
        match self {
            Self::Disk(folder) => folder.join(file).is_file(),
            Self::Memory(files) => files.contains(file),
        }
    }

    /// The names of the folders it has, in alphabetical order.
    ///
    /// # Errors
    /// Fails when it cannot be read.
    pub fn folders(&self) -> io::Result<Vec<String>> {
        match self {
            Self::Disk(folder) => names(folder, Path::is_dir),
            Self::Memory(files) => Ok(files.folders().into_iter().map(str::to_owned).collect()),
        }
    }

    /// The names of the files it has, in alphabetical order, without those of its folders.
    ///
    /// # Errors
    /// Fails when it cannot be read.
    pub fn files(&self) -> io::Result<Vec<String>> {
        match self {
            Self::Disk(folder) => names(folder, Path::is_file),
            Self::Memory(files) => Ok(files.files().map(str::to_owned).collect()),
        }
    }

    /// The paths of all its files, those of its folders included.
    ///
    /// # Errors
    /// Fails when it or one of its folders cannot be read.
    pub fn paths(&self) -> io::Result<Vec<String>> {
        let folder = match self {
            Self::Disk(folder) => folder,
            Self::Memory(files) => return Ok(files.paths().map(str::to_owned).collect()),
        };
        let mut paths = Vec::new();
        for entry in WalkDir::new(folder) {
            let entry = entry?;
            let path = entry.path().strip_prefix(folder);
            let path = path.ok().filter(|_| entry.file_type().is_file());
            let path = path.and_then(Path::to_str);
            paths.extend(path.map(|path| path.replace(MAIN_SEPARATOR_STR, "/")));
        }
        Ok(paths)
    }

    /// What a file holds.
    ///
    /// # Errors
    /// Fails when it is missing or unreadable.
    pub fn read(&self, file: &str) -> io::Result<Vec<u8>> {
        match self {
            Self::Disk(folder) => fs::read(folder.join(file)),
            Self::Memory(files) => Ok(files.read(file).ok_or(io::ErrorKind::NotFound)?.to_vec()),
        }
    }

    /// The text of a file.
    ///
    /// # Errors
    /// Fails when it is missing, unreadable or not a text.
    pub fn read_text(&self, file: &str) -> io::Result<String> {
        match self {
            Self::Disk(folder) => fs::read_to_string(folder.join(file)),
            Self::Memory(_) => {
                let text = String::from_utf8(self.read(file)?);
                text.map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
            }
        }
    }

    /// Opens a file, to read it part after part.
    ///
    /// # Errors
    /// Fails when it is missing or cannot be opened.
    pub fn open(&self, file: &str) -> io::Result<ContentFile> {
        match self {
            Self::Disk(folder) => Ok(ContentFile::Disk(File::open(folder.join(file))?)),
            Self::Memory(files) => {
                let content = files.read(file).ok_or(io::ErrorKind::NotFound)?;
                Ok(ContentFile::Memory(Cursor::new(content)))
            }
        }
    }
}

impl From<PathBuf> for ContentFolder {
    fn from(folder: PathBuf) -> Self {
        Self::Disk(folder)
    }
}

impl From<&PathBuf> for ContentFolder {
    fn from(folder: &PathBuf) -> Self {
        Self::Disk(folder.clone())
    }
}

impl From<&Path> for ContentFolder {
    fn from(folder: &Path) -> Self {
        Self::Disk(folder.to_owned())
    }
}

/// The names of what is in a folder of the disk, in alphabetical order.
fn names(folder: &Path, is_wanted: impl Fn(&Path) -> bool) -> io::Result<Vec<String>> {
    let mut names = Vec::new();
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        if is_wanted(&entry.path()) {
            names.push(entry.file_name().to_string_lossy().into_owned());
        }
    }
    names.sort();
    Ok(names)
}

#[cfg(test)]
mod tests {
    use std::io::Read as _;

    use super::*;

    /// What can be told of a folder that has `b/c.toml`, `b/d/e.bin` and `f.txt`.
    fn check(folder: &ContentFolder) {
        assert!(folder.exists());
        assert!(!folder.join("gone").exists());
        assert_eq!(folder.folders().expect("a folder"), ["b"]);
        assert_eq!(folder.files().expect("a folder"), ["f.txt"]);
        let mut paths = folder.paths().expect("a folder");
        paths.sort();
        assert_eq!(paths, ["b/c.toml", "b/d/e.bin", "f.txt"]);
        let inside = folder.join("b");
        assert_eq!(inside.files().expect("a folder"), ["c.toml"]);
        assert!(inside.contains("d/e.bin") && !inside.contains("d") && !inside.contains("f.txt"));
        assert_eq!(inside.read_text("c.toml").expect("a file"), "é");
        assert_eq!(inside.read("d/e.bin").expect("a file"), [0xff, 1]);
        let mut read = Vec::new();
        let mut file = inside.open("d/e.bin").expect("a file");
        file.read_to_end(&mut read).expect("a file");
        assert_eq!(read, [0xff, 1]);
        let wrong = inside.read_text("d/e.bin").map_err(|error| error.kind());
        assert_eq!(wrong, Err(io::ErrorKind::InvalidData));
        let missing = inside.open("gone").map_err(|error| error.kind());
        assert_eq!(missing.err(), Some(io::ErrorKind::NotFound));
    }

    #[test]
    fn a_folder_in_memory_is_read_as_one_of_the_disk() {
        let files = [
            ("b/c.toml", "é".as_bytes()),
            ("b/d/e.bin", &[0xff, 1]),
            ("f.txt", &[]),
        ];
        let root = std::env::temp_dir().join(format!("capsule_content_folder_{}", std::process::id()));
        for (path, content) in files {
            let path = root.join(path);
            fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
            fs::write(path, content).expect("a file");
        }
        check(&ContentFolder::from(&root));
        fs::remove_dir_all(&root).expect("the folder is removed");
        let files = files.map(|(path, content)| (path.to_owned(), content.to_vec()));
        check(&ContentFolder::Memory(MemoryFolder::new(
            "prize".to_owned(),
            files.into(),
        )));
    }
}
