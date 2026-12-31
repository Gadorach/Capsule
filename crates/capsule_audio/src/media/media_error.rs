use thiserror::Error;

/// Why the file of a mod cannot be played.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum MediaError {
    /// The file is damaged, or of an unknown kind.
    #[error("the file is not WAV, Ogg Vorbis, FLAC or MP3, or it is damaged")]
    Unreadable(#[from] symphonia::core::errors::Error),
    /// The file has no sound.
    #[error("the file has no sound")]
    MissingSound,
    /// The file does not say how many samples a second has.
    #[error("the file has no rate")]
    MissingRate,
}
