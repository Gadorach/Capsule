use serde::{Deserialize, Serialize};

/// Where a part that a borg holds goes when it poses, whatever holds it, along the axes of the camera.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlacedPart {
    /// Its turns around the X, Y and Z axes of the camera, in the order of those of the borg, in degrees.
    pub turn: [f32; 3],
    /// Its place from the one the camera looks at, in the units of the model.
    pub place: [f32; 3],
}
