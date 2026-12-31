use thiserror::Error;

/// The text does not tell where a value is.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("`{text}` is not the place of a field")]
pub struct PlaceError {
    /// The text.
    pub text: String,
}
