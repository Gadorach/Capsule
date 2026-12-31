use serde::{Deserialize, Serialize};

use super::{ExplosionSound, SoundName, VoiceRules};

/// What is heard in a battle.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BattleSoundRules {
    /// Size under which a unit makes the sounds of the small ones.
    pub small_size: f32,
    /// Size over which a unit makes the sounds of the large ones.
    pub large_size: f32,
    /// Sizes over which the hits on a unit make the sounds of the next larger size.
    pub hit_sizes: Vec<f32>,
    /// Fewest ticks between two hits heard on the same unit.
    pub hit_ticks: u32,
    /// Sound of something that is struck and guards what is behind it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub guard: Option<SoundName>,
    /// Sound of an obstacle that breaks.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub obstacle: Option<SoundName>,
    /// Sound held as long as a jet of a unit burns.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub jets: Option<String>,
    /// What is heard after a unit has exploded.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub explosion: Option<ExplosionSound>,
    /// Who speaks for the units.
    pub voices: VoiceRules,
    /// How loud a sound is where it is made.
    pub placement: SoundPlacement,
}

impl BattleSoundRules {
    /// The one of three things that suits a unit of some size, `usual` being for the sizes without their own.
    pub fn for_size<T>(&self, size: f32, usual: T, small: Option<T>, large: Option<T>) -> T {
        let other = if size < self.small_size {
            small
        } else if size > self.large_size {
            large
        } else {
            None
        };
        other.unwrap_or(usual)
    }
}

/// How loud a sound is where it is made.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SoundPlacement {
    /// Steps of the volume from silence to the loudest sounds.
    pub steps: f32,
    /// Distance to the camera over which a sound loses a step.
    pub step_distance: f32,
    /// Most steps a sound can lose.
    pub most_lost_steps: f32,
    /// Share of the way from the camera to the unit it follows, where the near sounds of this unit are heard.
    pub near_share: f32,
}
