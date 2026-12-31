use std::io;
use std::sync::Arc;

use thiserror::Error;

use super::{Repeat, SoundStream};
use crate::adx::{AdxError, AdxStream};
use crate::media::{MediaError, MediaStream};

/// Why a file cannot be played.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum RecordingError {
    /// The file cannot be read.
    #[error("cannot read the sound file")]
    Unreadable(#[from] io::Error),
    /// The file of the disc is damaged.
    #[error("cannot decode the ADX file")]
    Adx(#[from] AdxError),
    /// The file is damaged, or of an unknown kind.
    #[error("cannot decode the sound file")]
    Media(#[from] MediaError),
}

/// Opens a file that holds one sound: ADX as on the disc, WAV, Ogg Vorbis, FLAC or MP3.
///
/// Without any part to repeat, an ADX file repeats the one it names itself.
///
/// # Errors
/// Fails when the file is damaged or of another kind.
pub fn open_recording(
    file: Arc<[u8]>,
    repeat: Option<Repeat>,
) -> Result<Box<dyn SoundStream>, RecordingError> {
    if AdxStream::recognises(&file) {
        return Ok(Box::new(AdxStream::open(file, repeat)?));
    }
    Ok(Box::new(MediaStream::open(file, repeat)?))
}
