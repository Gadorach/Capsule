use serde::{Deserialize, Serialize};

use super::SoundName;

/// A sound that goes on as long as a unit asks for it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeldSound {
    /// Name it is asked by.
    pub name: String,
    /// Sound that starts and goes on.
    pub start: SoundName,
    /// Sound of its end.
    pub end: SoundName,
    /// Whether the player who is this unit hears it from close by.
    #[serde(default)]
    pub is_near: bool,
    /// Milliseconds before it starts again.
    pub lasts: u32,
    /// Place among the sounds a unit holds, each one having a single sound at a time.
    pub place: u32,
}
