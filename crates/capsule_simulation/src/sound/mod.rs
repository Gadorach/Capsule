//! Battle sound decisions shared by frontends. Decoding and mixing belong
//! to the audio device owner and do not affect the battle's random stream.

mod battle_speakers;
mod battle_voices;
mod heard_voice;
mod held_sounds;
mod sound_place;
mod speech_request;
mod table_rows;
mod talks;
mod unit_speaker;

pub use battle_speakers::BattleSpeakers;
pub use battle_voices::{BattleVoices, ChosenLine};
pub use heard_voice::{HeardVoice, SpeechNote};
pub use held_sounds::{HeldChange, HeldSounds};
pub use sound_place::SoundPlace;
pub use speech_request::SpeechRequest;
pub use talks::Talks;
pub use unit_speaker::UnitSpeaker;

/// A unit with its own words takes precedence over incidental remarks.
pub const WORDS_PRIORITY: u32 = 254;
