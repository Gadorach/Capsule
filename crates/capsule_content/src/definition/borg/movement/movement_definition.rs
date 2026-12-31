use serde::{Deserialize, Serialize};

use super::{AirJump, Boost, Dash, Gauge, Gravity, Jetpack, Jump, Run, SpeedLimits, Walk};

/// How a borg moves.
///
/// Speeds are distances per tick, accelerations are changes of speed per tick.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MovementDefinition {
    /// First steps, while the borg turns to its direction.
    pub walk: Walk,
    /// Moving on the ground.
    pub run: Run,
    /// Leaving the ground.
    pub jump: Jump,
    /// Jumping again in the air.
    pub air_jump: AirJump,
    /// Flying while the jump button is held.
    pub jetpack: Jetpack,
    /// Quick step on the ground.
    pub dash: Dash,
    /// Quick move in the air.
    pub boost: Boost,
    /// Falling.
    pub gravity: Gravity,
    /// Fastest moves.
    #[serde(default)]
    pub limits: SpeedLimits,
    /// What quick moves and flying consume.
    pub gauge: Gauge,
    /// Whether jets push it when it leaves the ground or moves quickly.
    pub is_on_jets: bool,
    /// Whether it raises dust when it slides on the ground.
    #[serde(default)]
    pub raises_dust: bool,
}
