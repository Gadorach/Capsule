use std::io;
use std::path::PathBuf;

use capsule_content::layer::LayerError;
use thiserror::Error;
use toml_edit::TomlError;

use crate::editor::EditorError;
use crate::settings::SettingsError;

/// Why a script cannot be opened or saved.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum ScriptEditorError {
    /// The mod that receives the scripts cannot be used.
    #[error(transparent)]
    Mod(#[from] EditorError),
    /// A file of the script cannot be read.
    #[error(transparent)]
    Layer(#[from] LayerError),
    /// A file cannot be read or written.
    #[error(transparent)]
    File(#[from] SettingsError),
    /// The definition the script goes with is not valid.
    #[error("`{}` is not valid", path.display())]
    Definition {
        /// The file.
        path: PathBuf,
        /// The failure.
        #[source]
        source: Box<TomlError>,
    },
    /// A file cannot be removed.
    #[error("cannot remove `{}`", path.display())]
    Remove {
        /// The file.
        path: PathBuf,
        /// The failure.
        #[source]
        source: io::Error,
    },
}
