use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::PlacingError;
use super::placing_error::unreadable;
use crate::release::{FileDigest, Release, UPDATE_FOLDER, VERSION_FILE};

/// Where the files of the next release wait, under their own paths.
const WAITING_FOLDER: &str = "files";
/// Where the files of the former release are until the next one is placed.
const FORMER_FOLDER: &str = "former";
/// Where the packed files are while they are downloaded.
const PARTS_FOLDER: &str = "parts";
/// What tells that a release is being placed.
const PLAN_FILE: &str = "placing.toml";
/// What only one game at a time holds.
const LOCK_FILE: &str = "lock";
/// What the name of the former program has before its extension.
const FORMER_PROGRAM: &str = "old";

/// The folder of a copy of the game, and where the next release waits inside it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameFolder(PathBuf);

impl GameFolder {
    /// Uses the folder of a copy.
    #[must_use]
    pub const fn new(path: PathBuf) -> Self {
        Self(path)
    }

    /// The release this copy is, unless it is not one.
    ///
    /// # Errors
    /// Fails when the file that tells it cannot be read or is not valid.
    pub fn release(&self) -> Result<Option<Release>, PlacingError> {
        read_release(self.file(VERSION_FILE))
    }

    /// Where a file of the game is.
    #[must_use]
    pub fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    /// What a file of a release has, unless it is not there or is no longer as the release has it.
    ///
    /// # Errors
    /// Fails when the file is there and cannot be read.
    pub fn released(&self, release: &Release, name: &str) -> io::Result<Option<Vec<u8>>> {
        let Some(known) = release.files.get(name) else {
            return Ok(None);
        };
        match fs::read(self.file(name)) {
            Ok(bytes) => Ok(Some(bytes).filter(|bytes| FileDigest::of(bytes) == known.digest)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// The release that waits, unless it does not have all its files yet.
    pub(crate) fn waiting_release(&self) -> Result<Option<Release>, PlacingError> {
        read_release(self.waiting(VERSION_FILE))
    }

    /// Where a file of the next release waits.
    pub(crate) fn waiting(&self, name: &str) -> PathBuf {
        self.waiting_folder().join(name)
    }

    /// Where all of them wait.
    pub(super) fn waiting_folder(&self) -> PathBuf {
        self.update_folder().join(WAITING_FOLDER)
    }

    /// Where the packed bytes of a file are while it is downloaded.
    pub(crate) fn part(&self, digest: &FileDigest) -> PathBuf {
        self.parts_folder().join(digest.to_string())
    }

    /// Where all of them are.
    pub(super) fn parts_folder(&self) -> PathBuf {
        self.update_folder().join(PARTS_FOLDER)
    }

    /// Where a file of the former release is while the next one is placed.
    ///
    /// The program is running then, and stays next to where it was for the player to find it if the computer stops.
    pub(super) fn former(&self, name: &str, program: &str) -> PathBuf {
        if name == program {
            self.former_program(program)
        } else {
            self.former_folder().join(name)
        }
    }

    /// Where the program of the former release is.
    pub(super) fn former_program(&self, program: &str) -> PathBuf {
        let own = self.file(program);
        match own.extension().map(|extension| extension.to_string_lossy()) {
            Some(extension) => own.with_extension(format!("{FORMER_PROGRAM}.{extension}")),
            None => own.with_extension(FORMER_PROGRAM),
        }
    }

    /// Where its other files are.
    pub(super) fn former_folder(&self) -> PathBuf {
        self.update_folder().join(FORMER_FOLDER)
    }

    /// The file that tells what is being placed.
    pub(super) fn plan(&self) -> PathBuf {
        self.update_folder().join(PLAN_FILE)
    }

    /// The file that only one game at a time holds.
    pub(super) fn lock(&self) -> PathBuf {
        self.update_folder().join(LOCK_FILE)
    }

    /// The folder of everything that is about the next release.
    pub(super) fn update_folder(&self) -> PathBuf {
        self.0.join(UPDATE_FOLDER)
    }

    /// The folder itself.
    pub(super) fn root(&self) -> &Path {
        &self.0
    }
}

fn read_release(path: PathBuf) -> Result<Option<Release>, PlacingError> {
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(unreadable(path)(error)),
    };
    let release = Release::read(&text);
    release
        .map(Some)
        .map_err(|source| PlacingError::Release { path, source })
}
