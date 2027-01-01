use capsule_audio::voices::VoiceRegister;
use serde::{Deserialize, Serialize};

use super::battle::Talks;
use capsule_simulation::sound::SpeechNote;

/// Who speaks and who is about to at a moment of a game, on which what comes next depends.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SoundsPast {
    /// What the next words of the units come from.
    pub(super) chance: u64,
    pub(super) talks: Talks,
    pub(super) register: VoiceRegister,
    pub(super) speeches: Vec<SpeechNote>,
}
