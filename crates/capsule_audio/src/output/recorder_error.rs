use std::path::PathBuf;

use thiserror::Error;

/// Why a recording could not be written.
#[derive(Debug, Error)]
#[error("cannot write the sound file {}", path.display())]
pub struct RecorderError {
    /// Where the recording was to be written.
    pub path: PathBuf,
    /// Cause reported by the writer.
    #[source]
    pub source: hound::Error,
}
