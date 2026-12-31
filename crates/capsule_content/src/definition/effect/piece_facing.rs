use serde::{Deserialize, Serialize};

/// How a piece of an effect shows its Z axis to the camera.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PieceFacing {
    /// This axis points at the camera.
    Camera,
    /// It stands upright, this axis being on the side of the camera.
    Upright,
}
