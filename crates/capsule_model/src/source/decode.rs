use super::SourceFile;
use crate::DecodeError;

/// What can be made from a file.
pub trait Decode: Sized {
    /// Decodes a file, whichever of the known formats it has.
    ///
    /// # Errors
    /// Fails when the file is damaged or of another kind, or when a file it names is missing.
    fn decode(file: &SourceFile<'_>) -> Result<Self, DecodeError>;
}
