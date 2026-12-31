//! WAV, Ogg Vorbis, FLAC and MP3, the formats of the sounds of the mods.

mod media_error;
mod media_stream;

pub use media_error::MediaError;
pub use media_stream::MediaStream;
