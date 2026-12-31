use serde::{Deserialize, Serialize};

/// Direction in which a projectile leaves when it is not aimed at a target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnaimedDirection {
    /// Along its axis.
    #[default]
    Axis,
    /// Along its axis, without going up or down.
    LevelAxis,
    /// In front of the unit.
    Front,
    /// Along the Z axis of another joint than its own.
    Joint(usize),
}
