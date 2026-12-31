use serde::{Deserialize, Serialize};

/// Height of the feet above the place of the unit, instead of the one the pose gives.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FeetHeight {
    /// A height of its own, for a unit of the usual size.
    Fixed(f32),
    /// A share of the one of the pose.
    Share(f32),
    /// The one of the pose again, after a height of its own.
    Pose,
}
