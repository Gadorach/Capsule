use serde::{Deserialize, Serialize};

use super::SoundName;

/// What is heard after a unit without hit points has exploded.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExplosionSound {
    /// The sound.
    pub sound: SoundName,
    /// Ticks after the explosion.
    pub delay: u32,
}
