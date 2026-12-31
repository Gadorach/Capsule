use serde::{Deserialize, Serialize};

/// How often the units speak on an occasion.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VoiceOccasion {
    /// Name of the occasion.
    pub occasion: String,
    /// Chance that something is said, out of 256.
    pub chance: u32,
    /// Chance that a commander speaks instead of the borg, out of 256.
    pub own_voice_chance: u32,
    /// Priority over what is being said, from 0.
    pub priority: u32,
    /// Whether the face of the commander who speaks appears.
    #[serde(default)]
    pub shows_face: bool,
}
