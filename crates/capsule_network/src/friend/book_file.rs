use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::FriendBook;
use crate::account::PublicKey;

/// Extension of the file.
const EXTENSION: &str = "json";
/// Extension of a file that is being written.
const UNFINISHED_EXTENSION: &str = "unfinished";

/// Where a computer keeps the friends of an account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookFile(PathBuf);

/// The friends of an account cannot be kept.
#[derive(Debug, thiserror::Error)]
pub enum BookFileError {
    /// The file cannot be read.
    #[error("the friends in {} cannot be read", path.display())]
    Unreadable {
        /// The file.
        path: PathBuf,
        /// Why.
        #[source]
        source: io::Error,
    },
    /// It is not what the game has written.
    #[error("the friends in {} are not valid", path.display())]
    Invalid {
        /// The file.
        path: PathBuf,
        /// Why.
        #[source]
        source: serde_json::Error,
    },
    /// It cannot be written.
    #[error("the friends in {} cannot be written", path.display())]
    Unwritable {
        /// The file.
        path: PathBuf,
        /// Why.
        #[source]
        source: io::Error,
    },
}

impl BookFile {
    /// The file of an account in the folder of all of them.
    #[must_use]
    pub fn new(folder: &Path, account: &PublicKey) -> Self {
        Self(folder.join(account.to_string()).with_extension(EXTENSION))
    }

    /// The friends, or nothing when the account has never been used on this computer.
    ///
    /// # Errors
    /// Fails when the file is there and cannot be used.
    pub fn read(&self) -> Result<Option<FriendBook>, BookFileError> {
        let path = || self.0.clone();
        let text = match fs::read(&self.0) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(source) => return Err(BookFileError::Unreadable { path: path(), source }),
        };
        let book = serde_json::from_slice(&text);
        book.map_err(|source| BookFileError::Invalid { path: path(), source })
    }

    /// Writes the friends, the previous file staying whole until the new one is.
    ///
    /// # Errors
    /// Fails when the file cannot be written.
    pub fn write(&self, book: &FriendBook) -> Result<(), BookFileError> {
        let unfinished = self.0.with_extension(UNFINISHED_EXTENSION);
        let text = serde_json::to_vec_pretty(book).map_err(io::Error::from);
        let made = self.0.parent().map_or(Ok(()), fs::create_dir_all);
        let written = made.and(text).and_then(|text| fs::write(&unfinished, text));
        written
            .and_then(|()| fs::rename(&unfinished, &self.0))
            .map_err(|source| BookFileError::Unwritable {
                path: self.0.clone(),
                source,
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::friend::{FriendEntry, FriendTie, PartedPlayer};

    #[test]
    fn the_friends_are_read_again() {
        let folder = std::env::temp_dir().join(format!("capsule_friends_{}", std::process::id()));
        let own = PublicKey::new([7; PublicKey::BYTES]);
        let file = BookFile::new(&folder, &own);
        assert_eq!(file.read().expect("no file"), None);
        let mut book = FriendBook::default();
        book.write(FriendEntry {
            name: "Mana".parse().expect("a name"),
            key: PublicKey::new([1; PublicKey::BYTES]),
            tie: FriendTie::Asked,
            vow: None,
        });
        book.part(PartedPlayer {
            key: PublicKey::new([2; PublicKey::BYTES]),
            is_told: true,
        });
        file.write(&book).expect("a written file");
        assert_eq!(file.read().expect("a valid file"), Some(book));
        fs::write(&file.0, "{").expect("another file");
        assert!(matches!(file.read(), Err(BookFileError::Invalid { .. })));
        fs::remove_dir_all(&folder).expect("a folder of the test");
    }
}
