use std::collections::BTreeSet;
use std::sync::Arc;

use capsule_model::material::TexturePlacement;
use capsule_model::scene::PieceAnimation;

use super::{DocumentMaterial, DocumentMovement, ModelDocument};

impl ModelDocument {
    /// The materials of the surfaces of a part that are still there.
    #[must_use]
    pub fn materials_of(&self, part: usize) -> BTreeSet<usize> {
        let surfaces = self.surfaces_of(part);
        surfaces.map(|(_, surface)| surface.material).collect()
    }

    /// How a texture of a material is placed when no movement moves it, if the material has it.
    #[must_use]
    pub fn placement_at_rest(&self, material: usize, layer: usize) -> Option<TexturePlacement> {
        let own = self.materials.get(material)?;
        let origin = own.source.unwrap_or(material);
        let texture = own.material.layers.get(layer)?;
        Some(self.base.placement_at_rest(origin, layer, texture))
    }

    /// Changes a material whose textures keep their positions.
    pub fn change_material(&mut self, position: usize, material: DocumentMaterial) {
        if let Some(own) = self.materials.get_mut(position) {
            *own = Arc::new(material);
            self.place_layers(position);
        }
    }

    /// Gives a surface a copy of its material that no other one has, and tells its position.
    ///
    /// The movements do to the copy what they do to the first one.
    pub fn own_material(&mut self, surface: usize) -> Option<usize> {
        let own = self.surfaces.get_mut(surface)?;
        let (first, copy) = (own.material, self.materials.len());
        let material = self.materials.get(first)?;
        let is_of_file = first < self.base.model.materials.len();
        let material = DocumentMaterial {
            // The copy is one of its own, and has no name to be told apart from the first one.
            name: None,
            material: material.material.clone(),
            source: material.source.or_else(|| is_of_file.then_some(first)),
        };
        Arc::make_mut(own).material = copy;
        self.materials.push(Arc::new(material));
        self.change_movements(first, |animation| animation.copy_material(first, copy));
        Some(copy)
    }

    /// Takes a texture of a material away, what the movements do to the next ones following them.
    pub fn remove_layer(&mut self, material: usize, layer: usize) {
        let own = self.materials.get_mut(material);
        if let Some(own) = own.filter(|own| layer < own.material.layers.len()) {
            Arc::make_mut(own).material.layers.remove(layer);
            self.change_movements(material, |animation| animation.remove_layer(material, layer));
            self.place_layers(material);
        }
    }

    /// Makes the movements start from the textures of a material as they are placed now.
    pub(super) fn place_layers(&mut self, material: usize) {
        let count = self
            .materials
            .get(material)
            .map_or(0, |own| own.material.layers.len());
        let placements: Vec<_> = (0..count)
            .map(|layer| self.placement_at_rest(material, layer))
            .collect();
        self.change_movements(material, |animation| {
            animation.place_layers(material, |layer| placements.get(layer).copied().flatten());
        });
    }

    /// Changes the movements that change a material, those that stay the same being still shared.
    fn change_movements(&mut self, material: usize, change: impl Fn(&mut PieceAnimation)) {
        let changing = |movement: &&mut Arc<DocumentMovement>| {
            !movement.is_removed && movement.animation.material(material).is_some()
        };
        for movement in self.movements.iter_mut().filter(changing) {
            let mut changed = movement.as_ref().clone();
            change(&mut changed.animation);
            if changed.animation != movement.animation {
                *movement = Arc::new(changed);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use capsule_model::edit::MovementOwner;
    use capsule_model::material::TextureLayer;
    use capsule_model::scene::{LayerProperty, MaterialProperty, SceneFile};
    use capsule_model::texture::TextureImage;
    use glam::Vec2;

    use super::*;
    use crate::document::testing::two_parts;
    use crate::movement::line_key;
    use crate::movement::testing::coloured;

    /// The two parts, whose material has two textures.
    ///
    /// A movement of the first part colours the material, moves its second texture and gives an amount to the first
    /// one, and one of the second part gives an amount to the second one.
    fn dressed_parts() -> ModelDocument {
        let mut scene = SceneFile::clone(&two_parts().base);
        let rest = |across| TexturePlacement {
            translation: Vec2::X * across,
            repeat: Vec2::splat(2.0),
            ..TexturePlacement::default()
        };
        let rests = [rest(0.25), rest(0.5)];
        scene.model.textures = vec![TextureImage::new(1, 1, vec![0; 4]); 2];
        scene.model.materials[0].layers = [0, 1]
            .map(|texture| TextureLayer {
                placement: rests[texture].affine(),
                ..TextureLayer::showing(texture)
            })
            .into();
        let mut moving = coloured();
        let changes = moving.material_mut(0);
        changes.layer_mut(0, rests[0]).amount.keys = vec![line_key(0.0, 0.5)];
        changes.layer_mut(1, rests[1]).scale[0].keys = vec![line_key(0.0, 1.0), line_key(9.0, 4.0)];
        let mut fading = PieceAnimation::default();
        let layer = fading.material_mut(0).layer_mut(1, rests[1]);
        layer.amount.keys = vec![line_key(3.0, 0.75)];
        scene.pieces[0].animations = vec![moving];
        scene.pieces[1].animations = vec![fading];
        ModelDocument::open(scene, Vec::new())
    }

    /// What a movement of the document changes of a material.
    fn changed(document: &ModelDocument, movement: usize, material: usize) -> Vec<MaterialProperty> {
        let animation = document.movements[movement].animation.material(material);
        animation
            .into_iter()
            .flat_map(|animation| animation.properties())
            .collect()
    }

    /// The document as its file and what was changed since make it, after having checked the game has the same.
    fn opened_again(file: &ModelDocument, document: &ModelDocument) -> ModelDocument {
        let changes = document.changes();
        let resumed = file.resume(&changes).expect("the same model");
        let mut game = SceneFile::clone(&file.base);
        changes.apply(&mut game).expect("the same model");
        for movement in &document.movements {
            let MovementOwner::Part { part, index } = movement.owner else {
                panic!("a movement of a part");
            };
            assert_eq!(game.pieces[part].animations[index], movement.animation);
        }
        resumed
    }

    #[test]
    fn a_material_of_a_surface_alone_changes_as_the_first_one() {
        let file = dressed_parts();
        let mut document = file.clone();
        assert_eq!(document.own_material(1), Some(1));
        assert_eq!(document.materials_of(0), [0, 1].into());
        assert_eq!(document.materials[1].source, Some(0));
        let whole = [
            MaterialProperty::Diffuse,
            MaterialProperty::Layer {
                layer: 0,
                property: LayerProperty::Amount,
            },
            MaterialProperty::Layer {
                layer: 1,
                property: LayerProperty::Size,
            },
        ];
        assert_eq!(changed(&document, 0, 1), whole);
        assert_eq!(changed(&document, 0, 0), whole);
        assert_eq!(changed(&document, 1, 1).len(), 1);
        for (movement, frame) in [(0, 4.5), (1, 3.0)] {
            let animation = &document.movements[movement].animation;
            let looks = [0, 1].map(|material| {
                let rest = &document.materials[material].material;
                animation
                    .material(material)
                    .map(|animation| animation.sample(frame, rest))
            });
            assert!(looks[0].is_some() && looks[0] == looks[1]);
        }
        assert!(opened_again(&file, &document).is_same(&document));
        // A copy of the copy comes from the same material of the file.
        assert_eq!(document.own_material(1), Some(2));
        assert_eq!(document.materials[2].source, Some(0));
        assert!(opened_again(&file, &document).is_same(&document));
        assert_eq!(document.own_material(9), None);
    }

    #[test]
    fn a_texture_that_leaves_takes_what_the_movements_do_to_it() {
        let file = dressed_parts();
        let mut document = file.clone();
        document.remove_layer(0, 5);
        assert!(document.is_shared_with(&file));
        document.remove_layer(0, 0);
        let first = |property| MaterialProperty::Layer { layer: 0, property };
        assert_eq!(
            changed(&document, 0, 0),
            [MaterialProperty::Diffuse, first(LayerProperty::Size)]
        );
        assert_eq!(changed(&document, 1, 0), [first(LayerProperty::Amount)]);
        // The texture that is left moves from where it was.
        let rest = |document: &ModelDocument, layer: usize| {
            let animation = document.movements[0].animation.material(0);
            animation.map(|animation| animation.layers[layer].rest)
        };
        assert_eq!(rest(&document, 0), rest(&file, 1));
        assert!(opened_again(&file, &document).is_same(&document));
        document.remove_layer(0, 0);
        assert_eq!(changed(&document, 0, 0), [MaterialProperty::Diffuse]);
        assert!(changed(&document, 1, 0).is_empty());
        assert!(opened_again(&file, &document).is_same(&document));
    }

    #[test]
    fn a_texture_that_is_placed_in_another_way_moves_from_there() {
        let file = dressed_parts();
        let mut document = file.clone();
        let mut material = DocumentMaterial::clone(&document.materials[0]);
        let placed = TexturePlacement {
            translation: Vec2::Y,
            scale: Vec2::splat(4.0),
            repeat: Vec2::splat(2.0),
            ..TexturePlacement::default()
        };
        let before = material.clone();
        material.material.layers[1].placement = placed.affine();
        document.change_material(0, material);
        for movement in &document.movements {
            let layers = &movement.animation.materials[0].layers;
            let rest = layers.iter().find(|layer| layer.layer == 1);
            assert_eq!(rest.map(|layer| layer.rest), Some(placed));
        }
        assert!(opened_again(&file, &document).is_same(&document));
        document.change_material(0, before);
        assert!(document.is_same(&file) && document.changes().is_none());
    }
}
