use std::sync::Arc;

use capsule_audio::stream::Frame;
use capsule_film::picture::{FilmPicture, PictureRate};

use super::FilmOpeningError;

/// What the thread that reads a film gives.
#[derive(Debug)]
pub(super) enum FilmPart {
    /// The next picture.
    Picture {
        picture: Arc<FilmPicture>,
        rate: PictureRate,
    },
    /// The next moment of the sound.
    Sound(SoundPart),
    /// Why the film ends before its first picture.
    Failure(FilmOpeningError),
}

/// A moment of the sound of a film.
#[derive(Debug)]
pub(super) struct SoundPart {
    /// Number of frames in a second.
    pub(super) rate: u32,
    pub(super) is_mono: bool,
    pub(super) frames: Vec<Frame>,
}
