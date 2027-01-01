use capsule_audio::voices::VoiceRegister;
use capsule_simulation::sound::{SpeechNote, Talks};
use serde::{Deserialize, Serialize};

/// Who speaks and who is about to at a moment of a game, on which what comes next depends.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SoundsPast {
    /// What the next words of the units come from.
    pub chance: u64,
    /// Conversations waiting for a channel.
    pub talks: Talks,
    /// Active channels and time remaining.
    pub register: VoiceRegister,
    /// Speech metadata matched to channels by speech number.
    pub speeches: Vec<SpeechNote>,
}
