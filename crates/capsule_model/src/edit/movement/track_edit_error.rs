use thiserror::Error;

/// Why changes do not fit a track.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum TrackEditError {
    /// A key that is changed is not in the file.
    #[error("the key {key} is not in the file")]
    MissingKey {
        /// Its position.
        key: u32,
    },
}
