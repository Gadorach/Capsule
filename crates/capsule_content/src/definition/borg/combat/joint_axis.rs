use serde::{Deserialize, Serialize};

/// Axis of a joint, in one direction or the other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JointAxis {
    /// The first axis.
    X,
    /// The second axis, which points up in an upright joint.
    Y,
    /// The third axis, which points ahead in an upright joint.
    Z,
    /// The first axis, backwards.
    #[serde(rename = "-x")]
    MinusX,
    /// The second axis, backwards.
    #[serde(rename = "-y")]
    MinusY,
    /// The third axis, backwards.
    #[serde(rename = "-z")]
    MinusZ,
}

impl JointAxis {
    /// The same axis for a turn seen in a mirror that swaps the left and the right.
    #[must_use]
    pub const fn mirrored(self) -> Self {
        match self {
            Self::Y => Self::MinusY,
            Self::MinusY => Self::Y,
            Self::Z => Self::MinusZ,
            Self::MinusZ => Self::Z,
            Self::X | Self::MinusX => self,
        }
    }

    /// The direction of the axis among the ones of its joint.
    #[must_use]
    pub const fn direction(self) -> [f32; 3] {
        match self {
            Self::X => [1.0, 0.0, 0.0],
            Self::Y => [0.0, 1.0, 0.0],
            Self::Z => [0.0, 0.0, 1.0],
            Self::MinusX => [-1.0, 0.0, 0.0],
            Self::MinusY => [0.0, -1.0, 0.0],
            Self::MinusZ => [0.0, 0.0, -1.0],
        }
    }
}
