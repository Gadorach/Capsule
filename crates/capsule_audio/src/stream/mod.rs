//! Sounds that are decoded while they are played.

mod live_sound;
mod recording;
mod recording_length;
mod repeat;
mod sound_stream;

pub use live_sound::{LiveFormat, LiveSound};
pub use recording::{RecordingError, open_recording};
pub use recording_length::recording_length;
pub use repeat::Repeat;
pub use sound_stream::{Frame, SoundStream};
