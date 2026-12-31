use std::sync::Arc;

use capsule_model::interchange::NamedScene;

use super::known_names::KnownNames;
use crate::document::{DocumentTexture, ModelDocument};

/// Gives a model the images of a file, each one being added once.
#[derive(Debug)]
pub(super) struct ImageImport<'a> {
    file: &'a NamedScene,
    /// What each image of the file has become.
    places: Vec<Option<usize>>,
}

impl<'a> ImageImport<'a> {
    pub(super) fn new(file: &'a NamedScene) -> Self {
        Self {
            file,
            places: vec![None; file.scene.model.textures.len()],
        }
    }

    /// Puts what the file shows in the place of the images of the model that have the same names.
    pub(super) fn replace(&mut self, document: &mut ModelDocument, known: &KnownNames) {
        for (position, image) in self.file.scene.model.textures.iter().enumerate() {
            let own = self
                .file
                .names
                .textures
                .get(position)
                .and_then(|name| known.texture(name));
            let Some((own, texture)) = own.and_then(|own| Some((own, document.textures.get_mut(own)?)))
            else {
                continue;
            };
            self.places[position] = Some(own);
            let size = (texture.image.width, texture.image.height);
            if size != (image.width, image.height) || texture.image.pixels != image.pixels {
                let image = image.clone().in_place_of(&texture.image);
                Arc::make_mut(texture).image = image;
            }
        }
    }

    /// The position in the model of an image of the file, which is added unless the model already shows the same.
    pub(super) fn place(&mut self, document: &mut ModelDocument, position: usize) -> usize {
        let textures = &self.file.scene.model.textures;
        let (Some(place), Some(image)) = (self.places.get_mut(position), textures.get(position)) else {
            return document.textures.len();
        };
        *place.get_or_insert_with(|| {
            let same = document
                .textures
                .iter()
                .position(|texture| texture.image == *image);
            same.unwrap_or_else(|| {
                let name = self.file.names.textures.get(position);
                document.textures.push(Arc::new(DocumentTexture {
                    name: name.filter(|name| !name.is_empty()).cloned(),
                    image: image.clone(),
                }));
                document.textures.len() - 1
            })
        })
    }
}
