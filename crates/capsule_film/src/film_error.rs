use std::io;

use thiserror::Error;

use crate::video::PictureError;

/// Why a film cannot be shown.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum FilmError {
    /// The file cannot be read, or ends too early.
    #[error("cannot read the film")]
    Unreadable(#[source] io::Error),
    /// The file is not an MPEG-1 program stream.
    #[error("the film has {code:#010x} where one of its parts begins")]
    UnknownPart {
        /// What the file has there.
        code: u32,
    },
    /// The file is an MPEG-2 one.
    #[error("only MPEG-1 films can be shown")]
    UnsupportedVersion,
    /// A packet has a damaged beginning.
    #[error("a packet of the film is damaged")]
    DamagedPacket,
    /// The pictures are damaged, or of another kind.
    #[error("cannot decode the pictures of the film")]
    Pictures(#[from] PictureError),
    /// The film has no picture.
    #[error("the film has no picture")]
    Empty,
}
