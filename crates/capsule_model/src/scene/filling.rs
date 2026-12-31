use serde::{Deserialize, Serialize};

/// How something made for a picture of the original shape takes the room there is on a picture of another one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Filling {
    /// It keeps its shape and its size.
    #[default]
    Whole,
    /// It keeps its shape and its size, but its points on the sides of what the original shows go to the sides of the
    /// picture, and it can open somewhere to have more room inside.
    Reaching,
    /// It is as wide as the picture, and keeps its height.
    Across,
    /// It is as high as the picture, and keeps its width.
    Upwards,
    /// It is as wide and as high as the picture.
    Stretched,
    /// It grows until what the original shows covers the picture, and what goes beyond is lost.
    Covering,
}
