use std::borrow::Cow;
use std::sync::Arc;

use capsule_model::material::{Dye, Dyeable, Material};
use capsule_model::model::Model;
use capsule_model::texture::TextureImage;
use capsule_modelling::document::{DocumentMaterial, DocumentTexture, ModelDocument};
use capsule_render::model::{ModelResource, ModelStore};

/// The materials and the images of a model as the graphics card has them.
#[derive(Debug, Clone, Default)]
pub(super) struct ModelLook {
    /// The changes of colours that the game makes to the file.
    dyes: Vec<Dye>,
    materials: Vec<Material>,
    /// What they have been made from.
    sources: Vec<Arc<DocumentMaterial>>,
    textures: Vec<Arc<DocumentTexture>>,
}

impl ModelLook {
    /// The look of a model that is not stored yet, in the colours that some dyes give it.
    pub(super) const fn new(dyes: Vec<Dye>) -> Self {
        Self {
            dyes,
            materials: Vec::new(),
            sources: Vec::new(),
            textures: Vec::new(),
        }
    }

    /// The materials.
    pub(super) fn materials(&self) -> &[Material] {
        &self.materials
    }

    /// Stores the materials and the images again once some have changed, and tells whether any has.
    pub(super) fn follow(
        &mut self,
        document: &ModelDocument,
        models: &ModelStore,
        resource: &mut ModelResource,
    ) -> bool {
        let is_same = same(&self.sources, &document.materials) && same(&self.textures, &document.textures);
        if is_same {
            return false;
        }
        let materials = document.materials.iter();
        let mut look = Model {
            materials: materials.map(|shown| shown.material.clone()).collect(),
            ..Model::default()
        };
        look.dye(&self.dyes);
        let images = document.textures.iter().enumerate();
        let images = images.map(|(position, image)| {
            let is_stored = self
                .textures
                .get(position)
                .is_some_and(|stored| Arc::ptr_eq(stored, image));
            (!is_stored).then(|| self.dyed(&image.image))
        });
        let images: Vec<_> = images.collect();
        self.materials = look.materials;
        let images: Vec<_> = images.iter().map(Option::as_deref).collect();
        *resource = models.store_look(&self.materials, &images, resource);
        self.sources.clone_from(&document.materials);
        self.textures.clone_from(&document.textures);
        true
    }

    /// An image in the colours the game gives it.
    fn dyed<'a>(&self, image: &'a TextureImage) -> Cow<'a, TextureImage> {
        if self.dyes.is_empty() {
            return Cow::Borrowed(image);
        }
        let mut look = Model {
            textures: vec![image.clone()],
            ..Model::default()
        };
        look.dye(&self.dyes);
        look.textures.pop().map_or(Cow::Borrowed(image), Cow::Owned)
    }
}

/// Whether two lists hold the very same things.
fn same<T>(first: &[Arc<T>], second: &[Arc<T>]) -> bool {
    first.len() == second.len()
        && first
            .iter()
            .zip(second)
            .all(|(first, second)| Arc::ptr_eq(first, second))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_are_the_same_until_one_thing_is_replaced() {
        let first = [Arc::new(1), Arc::new(2)];
        assert!(same(&first, &first.clone()));
        assert!(!same(&first, &first[..1]));
        assert!(!same(&first, &[Arc::clone(&first[0]), Arc::new(2)]));
    }
}
