use thiserror::Error;

/// Why nothing can be heard.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum OutputError {
    /// The computer has no speakers or headphones.
    #[error("there is no sound output")]
    NoDevice,
    /// The output does not say how it works.
    #[error("cannot read the settings of the sound output")]
    Settings(#[source] cpal::Error),
    /// The output wants numbers of an unknown kind.
    #[error("the sound output wants samples of the unknown kind {format}")]
    UnknownFormat {
        /// The kind of numbers.
        format: cpal::SampleFormat,
    },
    /// The output refuses to play.
    #[error("cannot start the sound output")]
    Refused(#[source] cpal::Error),
}
