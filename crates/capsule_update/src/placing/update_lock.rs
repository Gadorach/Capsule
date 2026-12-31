use std::fs::{self, File, TryLockError};

use super::placing_error::unwritable;
use super::{GameFolder, PlacingError};

/// What lets a single game change its folder, until it is dropped.
#[derive(Debug)]
pub struct UpdateLock {
    // The system gives it back when the file is closed.
    _file: File,
}

impl UpdateLock {
    /// Takes it.
    ///
    /// # Errors
    /// Fails when another game has it, or when the folder cannot be written in.
    pub fn take(game: &GameFolder) -> Result<Self, PlacingError> {
        let (folder, path) = (game.update_folder(), game.lock());
        fs::create_dir_all(&folder).map_err(unwritable(folder.clone()))?;
        let file = File::create(&path).map_err(unwritable(path.clone()))?;
        match file.try_lock() {
            Ok(()) => Ok(Self { _file: file }),
            Err(TryLockError::WouldBlock) => Err(PlacingError::Busy { folder }),
            Err(TryLockError::Error(error)) => Err(unwritable(path)(error)),
        }
    }
}
