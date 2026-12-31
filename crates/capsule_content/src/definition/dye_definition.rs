use capsule_model::material::Dye;
use serde::{Deserialize, Serialize};

/// Colours of a model that become others, so that one file shows several things.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DyeDefinition {
    /// The changes, each colour taking the first one that is for it.
    pub changes: Vec<ColourChange>,
}

/// A change of the colours whose hue is between two others.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ColourChange {
    /// First and last hue it changes, in degrees, through 0 when the last one is the lower.
    pub hues: [f32; 2],
    /// Saturation from which a colour changes, from 0 to 1.
    #[serde(default)]
    pub least_saturation: f32,
    /// Degrees added to the hue.
    #[serde(default)]
    pub turn: f32,
    /// Multiplies the saturation.
    #[serde(default = "unchanged")]
    pub saturation: f32,
    /// Multiplies the brightness.
    #[serde(default = "unchanged")]
    pub brightness: f32,
}

const fn unchanged() -> f32 {
    1.0
}

impl From<&ColourChange> for Dye {
    fn from(change: &ColourChange) -> Self {
        Self {
            hues: change.hues,
            least_saturation: change.least_saturation,
            turn: change.turn,
            saturation: change.saturation,
            brightness: change.brightness,
        }
    }
}
