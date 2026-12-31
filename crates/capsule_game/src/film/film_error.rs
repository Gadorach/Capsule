use std::io;

use capsule_content::asset::AssetError;
use capsule_content::definition::common::DefinitionId;
use capsule_film::FilmError;
use thiserror::Error;

/// Why a film cannot be shown at all.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum FilmOpeningError {
    /// No film has this name.
    #[error("there is no film named `{film}`")]
    Unknown {
        /// The name.
        film: DefinitionId,
    },
    /// Its file cannot be opened.
    #[error(transparent)]
    Asset(#[from] AssetError),
    /// Its file is damaged, or of another kind.
    #[error(transparent)]
    Film(#[from] FilmError),
    /// The system refuses the thread that reads it.
    #[error("cannot start the thread that reads the film")]
    Thread(#[source] io::Error),
    /// The thread that reads it has stopped.
    #[error("the thread that reads the film has stopped")]
    ReaderStopped,
}
