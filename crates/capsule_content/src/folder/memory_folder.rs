use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;

/// What parts the folders of a path.
const SEPARATOR: char = '/';

/// A folder whose files are only in memory.
#[derive(Clone, PartialEq, Eq)]
pub struct MemoryFolder {
    /// What the messages call the folder that has all the files.
    name: String,
    /// Every file, by its path from that folder.
    files: Arc<BTreeMap<String, Arc<[u8]>>>,
    /// Path of this folder from that one, with a separator at its end unless it is that one.
    inside: String,
}

impl MemoryFolder {
    /// A folder that has some files, by their paths from it, whose folders are parted by `/`.
    ///
    /// `name` is what the messages call it.
    #[must_use]
    pub fn new(name: String, files: BTreeMap<String, Vec<u8>>) -> Self {
        let files = files.into_iter().map(|(path, content)| (path, content.into()));
        Self {
            name,
            files: Arc::new(files.collect()),
            inside: String::new(),
        }
    }

    /// One of its folders, whether it has any file or not.
    #[must_use]
    pub fn join(&self, folder: &str) -> Self {
        Self {
            inside: format!("{}{folder}{SEPARATOR}", self.inside),
            ..self.clone()
        }
    }

    /// What the messages call one of its files, or the folder itself when nothing is named.
    #[must_use]
    pub fn path_of(&self, file: &str) -> PathBuf {
        let mut path = PathBuf::from(&self.name);
        path.extend(
            [self.inside.as_str(), file]
                .into_iter()
                .filter(|part| !part.is_empty()),
        );
        path
    }

    /// What a file holds.
    #[must_use]
    pub fn read(&self, file: &str) -> Option<Arc<[u8]>> {
        self.files.get(&format!("{}{file}", self.inside)).cloned()
    }

    /// Whether it has a file.
    #[must_use]
    pub fn contains(&self, file: &str) -> bool {
        self.read(file).is_some()
    }

    /// The paths of all its files, those of its folders included.
    pub fn paths(&self) -> impl Iterator<Item = &str> {
        let own = self.files.range(self.inside.clone()..);
        own.map_while(|(path, _)| path.strip_prefix(&self.inside))
    }

    /// The names of the folders it has.
    #[must_use]
    pub fn folders(&self) -> BTreeSet<&str> {
        let paths = self.paths();
        paths
            .filter_map(|path| path.split_once(SEPARATOR))
            .map(|(folder, _)| folder)
            .collect()
    }

    /// The names of the files that are not in one of its folders.
    pub fn files(&self) -> impl Iterator<Item = &str> {
        self.paths().filter(|path| !path.contains(SEPARATOR))
    }

    /// The same folder with only some of its files, which are chosen by their paths.
    #[must_use]
    pub fn keeping(&self, is_kept: impl Fn(&str) -> bool) -> Self {
        let kept = self.paths().filter(|path| is_kept(path));
        let kept = kept.filter_map(|path| Some((format!("{}{path}", self.inside), self.read(path)?)));
        Self {
            files: Arc::new(kept.collect()),
            ..self.clone()
        }
    }
}

impl fmt::Debug for MemoryFolder {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sizes: BTreeMap<_, _> = self
            .files
            .iter()
            .map(|(path, content)| (path, content.len()))
            .collect();
        formatter
            .debug_struct("MemoryFolder")
            .field("name", &self.name)
            .field("inside", &self.inside)
            .field("sizes", &sizes)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder() -> MemoryFolder {
        let paths = ["a", "b/c", "b/d/e", "b/f", "bc/g"];
        let files = paths.map(|path| (path.to_owned(), path.as_bytes().to_vec()));
        MemoryFolder::new("prize".to_owned(), files.into())
    }

    #[test]
    fn a_folder_has_its_own_files_and_folders() {
        let folder = folder();
        assert_eq!(folder.folders(), ["b", "bc"].into());
        assert_eq!(folder.files().collect::<Vec<_>>(), ["a"]);
        let inside = folder.join("b");
        assert_eq!(inside.folders(), ["d"].into());
        assert_eq!(inside.files().collect::<Vec<_>>(), ["c", "f"]);
        assert_eq!(inside.paths().collect::<Vec<_>>(), ["c", "d/e", "f"]);
        assert_eq!(inside.read("d/e").as_deref(), Some(b"b/d/e".as_slice()));
        assert!(!inside.contains("a"));
        assert_eq!(inside.join("gone").paths().count(), 0);
    }

    #[test]
    fn messages_name_a_file_from_the_whole_folder() {
        let expected = PathBuf::from("prize").join("b/c");
        assert_eq!(folder().join("b").path_of("c"), expected);
        assert_eq!(folder().path_of(""), PathBuf::from("prize"));
    }

    #[test]
    fn files_can_be_left_out() {
        let kept = folder().join("b").keeping(|path| path != "f");
        assert_eq!(kept.paths().collect::<Vec<_>>(), ["c", "d/e"]);
    }
}
