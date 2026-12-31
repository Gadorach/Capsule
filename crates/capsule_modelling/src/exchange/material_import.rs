use std::collections::BTreeMap;
use std::sync::Arc;

use capsule_model::interchange::{NamedScene, SceneFormat};
use capsule_model::material::{ColourSource, LayerTarget, Material, TextureCoordinates, TextureLayer};

use super::ImportKind;
use super::image_import::ImageImport;
use super::known_names::KnownNames;
use super::rounded_material::{SAME_COLOUR, unrounded};
use crate::document::{DocumentMaterial, ModelDocument};

/// Gives a model the materials of a file, each one being added once.
#[derive(Debug)]
pub(super) struct MaterialImport<'a> {
    file: &'a NamedScene,
    known: &'a KnownNames,
    images: ImageImport<'a>,
    kind: ImportKind,
    /// What the materials of the file that are used have become.
    places: BTreeMap<usize, usize>,
}

impl<'a> MaterialImport<'a> {
    /// `document` is the model before any of its images changes.
    pub(super) fn new(
        file: &'a NamedScene,
        known: &'a KnownNames,
        kind: ImportKind,
        document: &mut ModelDocument,
    ) -> Self {
        let mut images = ImageImport::new(file);
        if kind == ImportKind::Replacement {
            images.replace(document, known);
        }
        Self {
            file,
            known,
            images,
            kind,
            places: BTreeMap::new(),
        }
    }

    /// The position in the model of a material of the file.
    ///
    /// The one that has the same name is used, and follows the one of the file when the surfaces are replaced.
    pub(super) fn place(&mut self, document: &mut ModelDocument, position: usize) -> usize {
        if let Some(place) = self.places.get(&position) {
            return *place;
        }
        let name = self
            .file
            .names
            .materials
            .get(position)
            .filter(|name| !name.is_empty());
        let same = name.and_then(|name| self.known.material(name));
        let place = match same {
            Some(place) => {
                if self.kind == ImportKind::Replacement {
                    self.follow(document, position, place);
                }
                place
            }
            None => self.add(document, position, name.cloned()),
        };
        self.places.insert(position, place);
        place
    }

    /// Makes a material of the model the one of the file.
    fn follow(&mut self, document: &mut ModelDocument, position: usize, place: usize) {
        let coming = self.file.scene.model.materials.get(position);
        let Some((coming, own)) = coming.zip(document.materials.get(place).cloned()) else {
            return;
        };
        let is_whole = |format: SceneFormat| format.tells_whole_materials();
        let look = if self.file.format.is_some_and(is_whole) {
            self.whole(document, coming, &own.material)
        } else {
            self.shown(document, coming, &own.material)
        };
        if own.material != look {
            let own = own.as_ref().clone();
            document.change_material(
                place,
                DocumentMaterial {
                    material: look,
                    ..own
                },
            );
        }
    }

    /// The material of a file that tells all of it, `own` being the one of the model.
    fn whole(&mut self, document: &mut ModelDocument, coming: &Material, own: &Material) -> Material {
        let mut look = unrounded(coming, own);
        for (position, layer) in look.layers.iter_mut().enumerate() {
            layer.texture = self.images.place(document, layer.texture);
            let own = own.layers.get(position).map(|own| own.texture);
            layer.texture = own
                .filter(|own| shows_same(document, *own, layer.texture))
                .unwrap_or(layer.texture);
        }
        look
    }

    /// A material of the model with the colour and the image of one of the file, where they are not the same.
    ///
    /// The rest of it stays, as the file has less to say of it than the game.
    fn shown(&mut self, document: &mut ModelDocument, coming: &Material, own: &Material) -> Material {
        let mut look = own.clone();
        // Some formats have no colour where they have an image.
        let is_told = |format: SceneFormat| format.has_colours_under_images();
        let has_colour = look.colour_source != ColourSource::Vertex
            && (coming.layers.is_empty() || self.file.format.is_none_or(is_told));
        if has_colour && !look.diffuse.abs_diff_eq(coming.diffuse, SAME_COLOUR) {
            look.diffuse = coming.diffuse;
        }
        if (look.alpha - coming.alpha).abs() > SAME_COLOUR {
            look.alpha = coming.alpha;
        }
        if let Some(layer) = coming.layers.first() {
            let texture = self.images.place(document, layer.texture);
            match look.layers.iter_mut().find(|layer| is_shown(layer)) {
                Some(own) if shows_same(document, own.texture, texture) => {}
                Some(own) => own.texture = texture,
                None => look.layers.push(TextureLayer {
                    texture,
                    ..layer.clone()
                }),
            }
        }
        look
    }

    fn add(&mut self, document: &mut ModelDocument, position: usize, name: Option<String>) -> usize {
        let material = self.file.scene.model.materials.get(position);
        let mut material = material.cloned().unwrap_or_default();
        for layer in &mut material.layers {
            layer.texture = self.images.place(document, layer.texture);
        }
        document.materials.push(Arc::new(DocumentMaterial {
            name,
            material,
            source: None,
        }));
        document.materials.len() - 1
    }
}

/// Whether two images of the model are the same.
fn shows_same(document: &ModelDocument, first: usize, second: usize) -> bool {
    let image = |position: usize| document.textures.get(position).map(|texture| &texture.image);
    image(first) == image(second)
}

/// Whether a layer is the one that a modelling program shows.
fn is_shown(layer: &TextureLayer) -> bool {
    layer.coordinates == TextureCoordinates::Surface && layer.target == LayerTarget::Diffuse
}
