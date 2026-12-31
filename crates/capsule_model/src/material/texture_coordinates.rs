use serde::{Deserialize, Serialize};

/// How a texture is laid on a surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextureCoordinates {
    /// With the coordinates stored in the vertices.
    #[default]
    Surface,
    /// As a reflection of the surroundings, following the normal seen from the camera.
    Reflection,
}
