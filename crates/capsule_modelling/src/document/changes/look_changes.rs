use std::sync::Arc;

use capsule_model::edit::{AddedMaterial, ImageEdit, LookEdit, MaterialEdit};
use capsule_model::material::Material;
use capsule_model::model::Model;

use crate::document::{DocumentMaterial, DocumentTexture, ModelDocument};

impl ModelDocument {
    /// Gives the model the materials and the images it had, `model` being the one of the file once changed.
    pub(super) fn resume_look(&mut self, edit: &LookEdit, model: &Model) {
        for (position, change) in &edit.materials {
            let made = model.materials.get(*position);
            if let Some((own, material)) = self.materials.get_mut(*position).zip(made) {
                *own = Arc::new(DocumentMaterial {
                    name: change.name.clone(),
                    material: material.clone(),
                    source: None,
                });
            }
        }
        let added = edit
            .added_materials
            .iter()
            .zip(model.materials.iter().skip(self.materials.len()));
        let added = added.map(|(added, material)| DocumentMaterial {
            name: added.changes.name.clone(),
            material: material.clone(),
            source: added.source,
        });
        self.materials.extend(added.map(Arc::new));
        for material in edit.changed_materials(self.base.model.materials.len()) {
            self.place_layers(material);
        }
        for (position, change) in &edit.images {
            let made = model.textures.get(*position);
            if let Some((own, image)) = self.textures.get_mut(*position).zip(made) {
                *own = Arc::new(DocumentTexture {
                    name: change.name.clone(),
                    image: image.clone(),
                });
            }
        }
        let added = edit
            .added_images
            .iter()
            .zip(model.textures.iter().skip(self.textures.len()));
        let added = added.map(|(added, image)| DocumentTexture {
            name: added.name.clone(),
            image: image.clone(),
        });
        self.textures.extend(added.map(Arc::new));
    }

    /// What has been changed in the materials and in the images since the file.
    pub(super) fn look_changes(&self) -> LookEdit {
        let (materials, images) = (&self.base.model.materials, &self.base.model.textures);
        let changed = |old: &Material, new: &DocumentMaterial| MaterialEdit {
            name: new.name.clone(),
            ..MaterialEdit::between(old, &new.material)
        };
        let old_materials = materials.iter().zip(&self.materials).enumerate();
        let old_materials = old_materials.map(|(position, (old, new))| (position, changed(old, new)));
        let added_materials = self.materials.iter().skip(materials.len()).map(|new| {
            let source = new
                .source
                .and_then(|source| Some((source, materials.get(source)?)));
            AddedMaterial {
                source: source.map(|(position, _)| position),
                changes: match source {
                    Some((_, source)) => changed(source, new),
                    None => changed(&Material::default(), new),
                },
            }
        });
        let old_images = images.iter().zip(&self.textures).enumerate();
        let old_images = old_images.map(|(position, (old, new))| {
            let edit = ImageEdit {
                name: new.name.clone(),
                picture: (*old != new.image).then(|| new.image.clone()),
            };
            (position, edit)
        });
        let added_images = self.textures.iter().skip(images.len()).map(|new| ImageEdit {
            name: new.name.clone(),
            picture: Some(new.image.clone()),
        });
        LookEdit {
            materials: old_materials.filter(|(_, edit)| !edit.is_none()).collect(),
            added_materials: added_materials.collect(),
            images: old_images.filter(|(_, edit)| !edit.is_none()).collect(),
            added_images: added_images.collect(),
        }
    }
}
