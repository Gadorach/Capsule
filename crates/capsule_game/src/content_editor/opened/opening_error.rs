use capsule_authoring::bench::BenchError;
use capsule_authoring::writing::WritingError;
use capsule_content::layer::LayerError;
use capsule_content::library::LibraryError;
use thiserror::Error;

use crate::editor::EditorError;
use crate::settings::SettingsError;

/// Why the definitions of a mod cannot be shown or written.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum OpeningError {
    /// The content of the game cannot be read.
    #[error(transparent)]
    Library(#[from] LibraryError),
    /// The definitions of the mod cannot be read.
    #[error(transparent)]
    Layer(#[from] LayerError),
    /// The definitions of the mod do not go with the others.
    #[error(transparent)]
    Bench(#[from] BenchError),
    /// The mod cannot be made.
    #[error(transparent)]
    Mod(#[from] EditorError),
    /// The files of the mod cannot be changed.
    #[error(transparent)]
    Files(#[from] WritingError),
    /// A file of the mod cannot be written.
    #[error(transparent)]
    File(#[from] SettingsError),
}
