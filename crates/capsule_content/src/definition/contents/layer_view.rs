use serde::{Deserialize, Serialize};

use crate::asset::AssetReference;
use crate::definition::common::left_out::is_unset;

/// Where a layer is seen from.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum LayerView {
    /// Straight ahead: places are counted from the upper left corner of the screen, X to the right and Y upwards.
    #[default]
    Flat,
    /// From the camera of a scene.
    Scene {
        /// The scene.
        scene: AssetReference,
        /// Position of the movement of the camera.
        #[serde(default, skip_serializing_if = "is_unset")]
        movement: usize,
        /// Moment of the movement, in frames.
        #[serde(default, skip_serializing_if = "is_unset")]
        frame: f32,
        /// Vertical field of view in degrees, or nothing for the one of the scene.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        field_of_view: Option<f32>,
    },
    /// From a place.
    Free {
        /// Place of the camera.
        eye: [f32; 3],
        /// Place the camera looks at.
        focus: [f32; 3],
        /// Vertical field of view, in degrees.
        field_of_view: f32,
        /// Turn of the picture, in degrees.
        #[serde(default, skip_serializing_if = "is_unset")]
        roll: f32,
    },
}
