use serde::{Deserialize, Serialize};

/// A part of a picture, in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PicturePart {
    /// Its upper left corner.
    pub corner: [u32; 2],
    /// Its width and its height.
    pub size: [u32; 2],
}
