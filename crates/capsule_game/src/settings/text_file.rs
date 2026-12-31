use std::fs;
use std::io;
use std::path::Path;

use serde::Serialize;
use serde::de::DeserializeOwned;

use super::SettingsError;

/// Extension of a file that is being written.
const UNFINISHED_EXTENSION: &str = "unfinished";

/// Reads a file, or nothing when it is missing.
pub(crate) fn read_file(path: &Path) -> Result<Option<String>, SettingsError> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(source) => Err(SettingsError::Unreadable {
            path: path.to_owned(),
            source,
        }),
    }
}

/// Reads a TOML file, the usual values standing for a missing one.
pub(super) fn read_text<T: Default + DeserializeOwned>(path: &Path) -> Result<T, SettingsError> {
    let Some(text) = read_file(path)? else {
        return Ok(T::default());
    };
    toml::from_str(&text).map_err(|source| SettingsError::Invalid {
        path: path.to_owned(),
        source: Box::new(source),
    })
}

/// Writes a TOML file.
pub(super) fn write_text(path: &Path, content: &impl Serialize) -> Result<(), SettingsError> {
    write_file(path, &toml::to_string_pretty(content)?)
}

/// Writes a file, the previous one staying whole until the new one is.
pub(crate) fn write_file(path: &Path, content: impl AsRef<[u8]>) -> Result<(), SettingsError> {
    let unwritable = |source| SettingsError::Unwritable {
        path: path.to_owned(),
        source,
    };
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).map_err(unwritable)?;
    }
    let unfinished = path.with_extension(UNFINISHED_EXTENSION);
    fs::write(&unfinished, content).map_err(unwritable)?;
    fs::rename(&unfinished, path).map_err(unwritable)
}
