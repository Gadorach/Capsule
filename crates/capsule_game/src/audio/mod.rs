//! What is heard, as the screens and the battles order it.

mod battle;
mod game_sounds;
mod heard_voice;
mod recording;
mod recording_lengths;
mod silence;
mod sound_book;
mod sound_clock;
mod sound_destination;
mod sound_loader;
mod sound_request;
mod sounds_past;
mod speaker_output;

pub use battle::{Listener, SoundPlace, SpeechRequest, UnitRequest, UnitSpeaker};
pub use game_sounds::GameSounds;
pub use heard_voice::HeardVoice;
pub use recording_lengths::recording_time;
pub use sound_request::SoundRequest;
pub use sounds_past::SoundsPast;
