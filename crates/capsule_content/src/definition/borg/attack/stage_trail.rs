use serde::{Deserialize, Serialize};

use super::MarkValue;

/// What the unit leaves behind again and again while a stage goes on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StageTrail {
    /// Name of the projectile in the borg.
    pub name: String,
    /// Ticks from one to the next.
    #[serde(default = "every_tick")]
    pub period: u32,
    /// Mark of the sequence it needs.
    #[serde(default)]
    pub mark: Option<MarkValue>,
    /// Ticks the first one is asked to wait for, each other one waiting for one tick less than the one before.
    #[serde(default)]
    pub first_delay: f32,
}

const fn every_tick() -> u32 {
    1
}
