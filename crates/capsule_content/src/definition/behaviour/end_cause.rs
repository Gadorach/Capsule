use serde::{Deserialize, Serialize};

/// What can end the flight of a projectile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EndCause {
    /// It has struck something it does not go through.
    Strikes,
    /// Something of the stage is in its way.
    Walls,
    /// It leaves the stage.
    Limits,
    /// It has lasted its ticks.
    Time,
    /// It has no hit points left.
    Health,
    /// It has come to what pulls the projectiles.
    Pull,
}
