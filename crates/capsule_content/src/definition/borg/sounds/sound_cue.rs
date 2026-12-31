use serde::{Deserialize, Serialize};

use crate::definition::audio::SoundName;

/// A sound a clip makes at one of its moments.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SoundCue {
    /// Moment, in frames of the clip when it repeats and in ticks since the clip started otherwise.
    pub at: f32,
    /// The sound.
    pub sound: SoundName,
    /// The sound of a small unit, when it is not the same.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub small: Option<SoundName>,
    /// The sound of a large unit, when it is not the same.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub large: Option<SoundName>,
    /// Whether the player who is this unit hears it from close by.
    #[serde(default)]
    pub is_near: bool,
    /// Whether it is made again each time the clip goes back.
    #[serde(default)]
    pub repeats: bool,
    /// Whether the legs make it, which go on while the upper body does something else.
    #[serde(default)]
    pub is_of_legs: bool,
}
