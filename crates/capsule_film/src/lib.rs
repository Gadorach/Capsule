//! Decodes the films of the disc and of the mods: MPEG-1 pictures with their sound.

mod film_error;
mod film_reader;
pub mod picture;
pub mod stream;
pub mod video;

pub use film_error::FilmError;
pub use film_reader::{FilmPart, FilmReader};
