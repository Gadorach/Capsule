use std::collections::BTreeMap;

use super::{AddedMaterial, ImageEdit, MaterialEdit};
use crate::edit::ModelEditError;
use crate::material::Material;
use crate::model::Model;

/// What has been changed in the materials of a model and in their images.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LookEdit {
    /// The materials of the file that have changed, by their positions.
    pub materials: BTreeMap<usize, MaterialEdit>,
    /// The materials that are added after them.
    pub added_materials: Vec<AddedMaterial>,
    /// The images of the file that have changed, by their positions.
    pub images: BTreeMap<usize, ImageEdit>,
    /// The images that are added after them, each one having a picture.
    pub added_images: Vec<ImageEdit>,
}

impl LookEdit {
    /// Whether it changes nothing.
    #[must_use]
    pub fn is_none(&self) -> bool {
        *self == Self::default()
    }

    /// Whether everything it changes and shows is in a model.
    pub(in crate::edit) fn check(&self, model: &Model) -> Result<(), ModelEditError> {
        let find = |material: usize| {
            let found = model.materials.get(material);
            found.ok_or(ModelEditError::MissingMaterial { material })
        };
        for (material, change) in &self.materials {
            if !change.fits(find(*material)?.layers.len()) {
                return Err(ModelEditError::OtherMaterial { material: *material });
            }
        }
        for added in &self.added_materials {
            let count = match added.source {
                Some(source) => find(source)?.layers.len(),
                None => 0,
            };
            if !added.changes.fits(count) {
                return Err(ModelEditError::OtherMaterial {
                    material: added.source.unwrap_or_default(),
                });
            }
        }
        let count = model.textures.len();
        let changed = self.images.keys().copied().filter(|image| *image >= count);
        let added = self.added_materials.iter().map(|added| &added.changes);
        let shown = self
            .materials
            .values()
            .chain(added)
            .flat_map(MaterialEdit::new_textures);
        let shown = shown.filter(|image| *image >= count + self.added_images.len());
        let unseen = self.added_images.iter().position(|image| image.picture.is_none());
        let unseen = unseen.map(|position| count + position);
        match changed.chain(shown).chain(unseen).next() {
            Some(image) => Err(ModelEditError::MissingImage { image }),
            None => Ok(()),
        }
    }

    /// A material of a model that has been checked, once it is changed or added.
    pub(in crate::edit) fn material(&self, model: &Model, position: usize) -> Option<Material> {
        let (source, changes) = match position.checked_sub(model.materials.len()) {
            Some(added) => {
                let added = self.added_materials.get(added)?;
                let source = added.source.and_then(|source| model.materials.get(source));
                (source, Some(&added.changes))
            }
            None => (model.materials.get(position), self.materials.get(&position)),
        };
        let mut material = source.cloned().unwrap_or_default();
        if let Some(changes) = changes {
            changes.apply(&mut material);
        }
        Some(material)
    }

    /// The material of a model that one of them is, or is a copy of, `count` being how many the model has.
    pub(in crate::edit) fn origin(&self, count: usize, position: usize) -> usize {
        let added = position.checked_sub(count);
        let added = added.and_then(|added| self.added_materials.get(added));
        added.and_then(|added| added.source).unwrap_or(position)
    }

    /// The positions of the materials that it changes or adds, `count` being how many the model has.
    pub fn changed_materials(&self, count: usize) -> impl Iterator<Item = usize> {
        let added = count..count + self.added_materials.len();
        self.materials.keys().copied().chain(added)
    }

    /// Changes the materials and the images of a model that has been checked.
    pub(in crate::edit) fn apply(&self, model: &mut Model) {
        let changed = self.changed_materials(model.materials.len());
        let changed = changed.filter_map(|position| Some((position, self.material(model, position)?)));
        for (position, material) in changed.collect::<Vec<_>>() {
            match model.materials.get_mut(position) {
                Some(own) => *own = material,
                None => model.materials.push(material),
            }
        }
        for (position, image) in &self.images {
            let picture = image.picture.clone();
            if let Some((texture, picture)) = model.textures.get_mut(*position).zip(picture) {
                *texture = picture;
            }
        }
        let added = self.added_images.iter().filter_map(|image| image.picture.clone());
        model.textures.extend(added);
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use super::*;
    use crate::material::TextureLayer;
    use crate::texture::TextureImage;

    fn picture(shade: u8) -> TextureImage {
        TextureImage::new(1, 1, vec![shade; 4])
    }

    fn model() -> Model {
        Model {
            materials: vec![Material {
                layers: vec![TextureLayer::showing(0)],
                ..Material::default()
            }],
            textures: vec![picture(1)],
            ..Model::default()
        }
    }

    fn showing(texture: usize) -> MaterialEdit {
        MaterialEdit {
            diffuse: Some(Vec3::X),
            added_layers: vec![TextureLayer::showing(texture)],
            ..MaterialEdit::default()
        }
    }

    #[test]
    fn a_material_and_an_image_change_and_others_are_added() {
        let seen = |shade| ImageEdit {
            picture: Some(picture(shade)),
            ..ImageEdit::default()
        };
        let edit = LookEdit {
            materials: [(0, showing(1))].into(),
            added_materials: vec![AddedMaterial {
                source: Some(0),
                changes: MaterialEdit::default(),
            }],
            images: [(0, seen(2))].into(),
            added_images: vec![seen(3)],
        };
        assert_eq!(edit.changed_materials(1).collect::<Vec<_>>(), [0, 1]);
        assert_eq!([0, 1, 2].map(|position| edit.origin(1, position)), [0, 0, 2]);
        let mut changed = model();
        assert_eq!(edit.check(&changed), Ok(()));
        edit.apply(&mut changed);
        assert_eq!(changed.textures, [picture(2), picture(3)]);
        assert_eq!(changed.materials[1], model().materials[0]);
        let layers = changed.materials[0].layers.iter().map(|layer| layer.texture);
        assert_eq!(layers.collect::<Vec<_>>(), [0, 1]);
    }

    #[test]
    fn what_the_model_does_not_have_is_refused() {
        let check = |edit: LookEdit| edit.check(&model()).expect_err("another model");
        let edit = |material, change| LookEdit {
            materials: [(material, change)].into(),
            ..LookEdit::default()
        };
        assert_eq!(
            check(edit(4, MaterialEdit::default())),
            ModelEditError::MissingMaterial { material: 4 }
        );
        assert_eq!(
            check(edit(0, showing(5))),
            ModelEditError::MissingImage { image: 5 }
        );
        let less = MaterialEdit {
            removed_layers: [3].into(),
            ..MaterialEdit::default()
        };
        assert_eq!(
            check(edit(0, less)),
            ModelEditError::OtherMaterial { material: 0 }
        );
        let unseen = LookEdit {
            added_images: vec![ImageEdit::default()],
            ..LookEdit::default()
        };
        assert_eq!(check(unseen), ModelEditError::MissingImage { image: 1 });
    }
}
