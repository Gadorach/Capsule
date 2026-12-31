use super::EditState;
use crate::movement::KeyOwner;

impl EditState {
    /// Gives a surface a copy of its material that no other one has, which the movements change as the first one.
    ///
    /// What is chosen of the first one is chosen of the copy.
    pub fn own_material(&mut self, surface: usize) {
        let first = self
            .document
            .surfaces
            .get(surface)
            .map(|surface| surface.material);
        let Some((first, copy)) = first.zip(self.document.own_material(surface)) else {
            return;
        };
        self.keys.follow(|property| {
            if property.owner() == KeyOwner::Material(first) {
                property.of(KeyOwner::Material(copy))
            } else {
                Some(property)
            }
        });
        self.nodes.settle(&self.document);
    }

    /// Takes a texture of a material away, with what the movements do to it.
    pub fn remove_layer(&mut self, material: usize, layer: usize) {
        self.document.remove_layer(material, layer);
        self.keys
            .follow(|property| property.without_layer(material, layer));
        self.nodes.settle(&self.document);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use capsule_model::edit::MovementOwner;
    use capsule_model::material::{TextureLayer, TexturePlacement};
    use capsule_model::scene::{BodyMotion, LayerProperty, MaterialProperty};

    use crate::document::DocumentMovement;
    use crate::document::testing::two_parts;
    use crate::movement::testing::coloured;
    use crate::movement::{KeyProperty, KeySelection, line_key};
    use crate::outline::{NodeSelection, OutlineNode};
    use crate::session::EditSession;

    const FADING: usize = 1;

    /// Work on the two parts, whose material has two textures, the amount of the second one having a key.
    ///
    /// The movement is played, and its keys and the second texture are chosen.
    fn session() -> EditSession {
        let mut document = two_parts();
        let layers = [0, 1].map(TextureLayer::showing);
        Arc::make_mut(&mut document.materials[0]).material.layers = layers.into();
        let mut animation = coloured();
        let layer = animation
            .material_mut(0)
            .layer_mut(FADING, TexturePlacement::default());
        layer.amount.keys = vec![line_key(2.0, 0.5)];
        let keys = KeySelection::of(&animation, |_| true);
        document.movements.push(Arc::new(DocumentMovement {
            name: None,
            owner: MovementOwner::Part { part: 0, index: 0 },
            animation,
            motion: BodyMotion::default(),
            source: None,
            is_removed: false,
        }));
        let mut session = EditSession::new(document, Arc::default());
        session.play(Some(0));
        session.choose_keys(keys);
        session.choose(NodeSelection::only(OutlineNode::Texture {
            surface: 0,
            layer: FADING,
            texture: FADING,
        }));
        session
    }

    /// What the chosen keys change.
    fn chosen(session: &EditSession) -> Vec<KeyProperty> {
        let changes = session.state().keys.changes();
        let mut properties: Vec<_> = changes.into_iter().map(|(property, _)| property).collect();
        properties.dedup();
        properties
    }

    const fn amount(material: usize, layer: usize) -> KeyProperty {
        KeyProperty::Material {
            material,
            property: MaterialProperty::Layer {
                layer,
                property: LayerProperty::Amount,
            },
        }
    }

    const fn colour(material: usize) -> KeyProperty {
        KeyProperty::Material {
            material,
            property: MaterialProperty::Diffuse,
        }
    }

    #[test]
    fn what_is_chosen_follows_the_texture_and_comes_back_when_it_is_undone() {
        let mut session = session();
        let before = session.document().clone();
        assert_eq!(chosen(&session), [colour(0), amount(0, 1)]);
        session.change("texture", |state| state.remove_layer(0, 0));
        assert_eq!(chosen(&session), [colour(0), amount(0, 0)]);
        let node = OutlineNode::Texture {
            surface: 0,
            layer: 0,
            texture: FADING,
        };
        assert_eq!(session.state().nodes, NodeSelection::only(node));
        session.end_change();
        session.change("texture", |state| state.remove_layer(0, 0));
        assert_eq!(chosen(&session), [colour(0)]);
        let node = OutlineNode::Material {
            surface: 0,
            material: 0,
        };
        assert_eq!(session.state().nodes, NodeSelection::only(node));
        session.undo();
        session.undo();
        assert!(session.document().is_shared_with(&before));
        assert_eq!(chosen(&session), [colour(0), amount(0, 1)]);
    }

    #[test]
    fn what_is_chosen_becomes_that_of_the_copy_of_the_material() {
        let mut session = session();
        let before = session.document().clone();
        session.change("own material", |state| state.own_material(0));
        assert_eq!(chosen(&session), [colour(1), amount(1, 1)]);
        let played = session.state().played().map(|(_, movement)| &movement.animation);
        let keys = played.map(|animation| KeySelection::of(animation, |_| true).keys.len());
        assert_eq!(keys, Some(20));
        session.undo();
        assert!(session.document().is_shared_with(&before));
    }
}
