use thiserror::Error;

/// Why the pictures of a film cannot be decoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum PictureError {
    /// A picture comes before the stream says how large it is.
    #[error("a picture comes before its size")]
    UnknownSize,
    /// The stream says that its pictures have no pixel.
    #[error("the pictures have no pixel")]
    EmptySize,
    /// The number of pictures in a second has no meaning.
    #[error("the rate {code} has no meaning")]
    UnknownRate {
        /// What the stream has.
        code: u32,
    },
    /// The stream is of the later standard.
    #[error("the pictures are not MPEG-1 ones")]
    UnsupportedVersion,
    /// The picture is made in a way the standard does not have, or that no film uses.
    #[error("pictures of the kind {kind} cannot be shown")]
    UnsupportedKind {
        /// What the stream has.
        kind: u32,
    },
    /// The picture does not say how long its movements are.
    #[error("a picture does not say how long its movements are")]
    MissingVectorSize,
    /// The stream has bits that mean nothing.
    #[error("a picture has bits that mean nothing")]
    UnknownCode,
    /// A block is outside the picture.
    #[error("a block is outside the picture")]
    BlockOutside,
    /// A block comes from outside the picture, or from a picture that is not there.
    #[error("a block comes from outside the other pictures")]
    MissingReference,
    /// A block has more than 64 coefficients.
    #[error("a block has too many coefficients")]
    TooManyCoefficients,
    /// The picture ends too early.
    #[error("a picture ends too early")]
    Truncated,
}
