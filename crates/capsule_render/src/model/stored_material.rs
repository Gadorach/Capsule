use capsule_model::material::Material;
use wgpu::BindGroup;

use super::{MAXIMUM_LAYERS, StoredPicture};
use crate::enlargement::PictureUse;

/// A material of a model, stored in the graphics card.
#[derive(Debug, Clone)]
pub(crate) struct StoredMaterial {
    pub(crate) binding: BindGroup,
    /// The pictures it shows, by their positions in the model, with the way each is shown.
    shown: Vec<(usize, PictureUse)>,
}

impl StoredMaterial {
    /// A material, bound to the pictures of its model.
    pub(super) fn new(material: &Material, binding: BindGroup) -> Self {
        let layers = material.layers.iter().take(MAXIMUM_LAYERS);
        Self {
            binding,
            shown: layers
                .map(|layer| (layer.texture, PictureUse::from(layer)))
                .collect(),
        }
    }

    /// Tells that a surface shows it, `pictures` being those of its model.
    pub(crate) fn see(&self, pictures: &[StoredPicture]) {
        for (position, shown) in &self.shown {
            if let Some(picture) = pictures.get(*position) {
                picture.see(*shown);
            }
        }
    }
}
