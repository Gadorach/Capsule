use glam::Vec3;
use serde::{Deserialize, Serialize};

use crate::edit::fields::{is_false, is_zero};
use crate::skeleton::Joint;

/// What has been changed in a joint, its positions among those of the part being the ones it always had.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct JointEdit {
    /// The name the player has given it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The joint it follows now, by its position in the part.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent: Option<usize>,
    /// Added to its position.
    #[serde(skip_serializing_if = "is_zero")]
    pub moved: Vec3,
    /// Added to its angles, in radians.
    #[serde(skip_serializing_if = "is_zero")]
    pub turned: Vec3,
    /// Added to its size.
    #[serde(skip_serializing_if = "is_zero")]
    pub resized: Vec3,
    /// Whether it shows nothing now.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_hidden: Option<bool>,
    /// Whether it always faces the camera now.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub faces_camera: Option<bool>,
    /// Whether it has been taken away, nothing using it any more.
    #[serde(skip_serializing_if = "is_false")]
    pub is_removed: bool,
}

impl JointEdit {
    /// Whether it changes nothing.
    #[must_use]
    pub fn is_none(&self) -> bool {
        *self == Self::default()
    }

    /// Changes the place of a joint.
    pub(super) fn place(&self, joint: &mut Joint) {
        joint.parent = self.parent.or(joint.parent);
        joint.translation += self.moved;
        joint.rotation += self.turned;
        joint.scale += self.resized;
    }
}
