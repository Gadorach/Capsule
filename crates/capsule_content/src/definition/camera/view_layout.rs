use serde::{Deserialize, Serialize};

/// How the screen is shared between several views of a battle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ViewLayout {
    /// Left, top, width and height of each view, in shares of the screen.
    pub parts: Vec<[f32; 4]>,
    /// What multiplies the distances of the camera.
    #[serde(default = "unchanged")]
    pub distance: f32,
    /// What multiplies the height of the point the camera first looks at.
    #[serde(default = "unchanged")]
    pub height: f32,
}

const fn unchanged() -> f32 {
    1.0
}

impl Default for ViewLayout {
    /// A single view on the whole screen.
    fn default() -> Self {
        Self {
            parts: vec![[0.0, 0.0, 1.0, 1.0]],
            distance: unchanged(),
            height: unchanged(),
        }
    }
}
