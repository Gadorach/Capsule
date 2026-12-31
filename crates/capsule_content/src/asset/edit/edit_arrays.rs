use std::collections::BTreeMap;

use capsule_model::edit::{ModelGeometry, MovementEdit, MovementOwner};
use capsule_model::texture::TextureImage;
use serde::{Deserialize, Serialize};

/// What is written of the changes of a model for programs only.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub(super) struct EditArrays {
    /// What has been changed in the triangles.
    pub(super) geometry: ModelGeometry,
    /// The pictures that take the place of the images of the file, by the positions of these.
    pub(super) pictures: BTreeMap<usize, TextureImage>,
    /// The pictures that are added, in their order.
    pub(super) added_pictures: Vec<TextureImage>,
    /// What has been changed in the movements.
    pub(super) movements: BTreeMap<MovementOwner, MovementEdit>,
}

impl EditArrays {
    /// Whether there is nothing in them.
    pub(super) fn is_empty(&self) -> bool {
        self.geometry.is_none()
            && self.pictures.is_empty()
            && self.added_pictures.is_empty()
            && self.movements.is_empty()
    }
}
