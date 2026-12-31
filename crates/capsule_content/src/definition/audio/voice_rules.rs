use serde::{Deserialize, Serialize};

/// Who speaks for the units of a battle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct VoiceRules {
    /// Number of the voice of the player.
    pub player: i64,
    /// Number of commanders who have a voice of their own.
    pub commanders: i64,
    /// Number of the voice of the borgs.
    pub borgs: i64,
}
