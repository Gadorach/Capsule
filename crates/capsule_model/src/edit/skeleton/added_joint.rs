use glam::Vec3;
use serde::{Deserialize, Serialize};

use crate::edit::fields::{is_false, is_one, is_zero};

/// A joint that the file does not have, which comes after those of its part.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AddedJoint {
    /// Its name, if it has any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The joint it follows, by its position in the part.
    pub parent: usize,
    /// Its position from its parent.
    #[serde(skip_serializing_if = "is_zero")]
    pub translation: Vec3,
    /// Its angles around X, Y and Z in radians.
    #[serde(skip_serializing_if = "is_zero")]
    pub rotation: Vec3,
    /// Its size.
    #[serde(skip_serializing_if = "is_one")]
    pub scale: Vec3,
    /// Whether it shows nothing unless a movement shows it.
    #[serde(skip_serializing_if = "is_false")]
    pub is_hidden: bool,
    /// Whether it always faces the camera.
    #[serde(skip_serializing_if = "is_false")]
    pub faces_camera: bool,
    /// Whether it has been taken away since, nothing using it any more.
    #[serde(skip_serializing_if = "is_false")]
    pub is_removed: bool,
}

impl Default for AddedJoint {
    fn default() -> Self {
        Self {
            name: None,
            parent: 0,
            translation: Vec3::ZERO,
            rotation: Vec3::ZERO,
            scale: Vec3::ONE,
            is_hidden: false,
            faces_camera: false,
            is_removed: false,
        }
    }
}
