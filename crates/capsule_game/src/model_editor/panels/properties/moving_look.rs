use capsule_model::edit::MovementOwner;
use capsule_model::material::TexturePlacement;
use capsule_model::scene::{MaterialProperty, PieceAnimation};
use capsule_modelling::movement::{KeyEdit, KeyPresence, KeyProperty, KeySelection};
use capsule_modelling::session::{EditOperation, EditState};

use super::property_rows::PropertyRows;
use crate::model_editor::opened::OpenedModel;

/// What the movement that is played does to a material at its frame, and what the player changes of it.
///
/// What has keys shows its numbers at the frame, and gets a key there when they change.
/// The rest is changed as it is at rest.
#[derive(Debug, Clone)]
pub(super) struct MovingLook {
    /// The material.
    material: usize,
    /// The model with the movement at its frame, unless none that can change the material is played.
    state: Option<EditState>,
    /// What the player changes.
    asked: Option<LookRequest>,
}

/// What the player asks for.
#[derive(Debug, Clone, Copy, PartialEq)]
enum LookRequest {
    /// Other numbers at the frame.
    Numbers(MaterialProperty, [f32; 3]),
    /// A key at the frame, or none when there is one.
    Key(MaterialProperty),
}

impl MovingLook {
    /// What the movement does to a material.
    pub(super) fn of(opened: &OpenedModel, material: usize) -> Self {
        let state = opened.session.state();
        let document = &state.document;
        let is_changed = state.played().is_some_and(|(_, movement)| {
            let part = movement.owner.part();
            matches!(movement.owner, MovementOwner::Part { .. })
                && document
                    .surfaces_of(part)
                    .any(|(_, surface)| surface.material == material)
        });
        Self {
            material,
            state: is_changed.then(|| EditState {
                document: document.clone(),
                movement: state.movement,
                frame: state.frame,
                ..EditState::default()
            }),
            asked: None,
        }
    }

    /// Draws the line of something the movement can change, and gives what it is at rest once this has changed.
    pub(super) fn show(
        &mut self,
        rows: &mut PropertyRows,
        property: MaterialProperty,
        rest: [f32; 3],
        row: impl FnOnce(&mut PropertyRows, &mut [f32; 3]),
    ) -> Option<[f32; 3]> {
        let presence = self.presence(property);
        let has_keys = presence.is_some_and(|presence| presence != KeyPresence::None);
        let moved = self.numbers(property).filter(|_| has_keys);
        let before = moved.unwrap_or(rest);
        let mut numbers = before;
        if rows.with_key(presence, |rows| row(rows, &mut numbers)) {
            self.asked = Some(LookRequest::Key(property));
        }
        if numbers == before {
            return None;
        }
        if moved.is_some() {
            self.asked = Some(LookRequest::Numbers(property, numbers));
            return None;
        }
        Some(numbers)
    }

    /// How a texture of the material is placed when it does not move.
    pub(super) fn placement(opened: &OpenedModel, material: usize, layer: usize) -> TexturePlacement {
        let placement = opened.document().placement_at_rest(material, layer);
        placement.unwrap_or_default()
    }

    /// Whether something has keys in the movement, and one at its frame.
    pub(super) fn presence(&self, property: MaterialProperty) -> Option<KeyPresence> {
        let state = self.state.as_ref()?;
        let animation = animation(state)?;
        Some(self.key_property(property).presence(animation, state.frame))
    }

    /// Does what the player asks for.
    pub(super) fn follow(self, opened: &mut OpenedModel) {
        let Some(asked) = self.asked else {
            return;
        };
        opened.hold_movement();
        let frame = opened.timeline.frame;
        let (property, numbers) = match asked {
            LookRequest::Numbers(property, numbers) => (self.key_property(property), numbers),
            LookRequest::Key(property) => {
                let property = self.key_property(property);
                let state = opened.session.state();
                let Some((animation, numbers)) = animation(state).zip(state.numbers(property, frame)) else {
                    return;
                };
                let is_there = property.presence(animation, frame) == KeyPresence::Here;
                let keys = KeySelection::at(animation, property, frame);
                opened.session.end_change();
                if is_there {
                    opened.session.choose_keys(keys);
                    opened.operate(EditOperation::EditKeys(KeyEdit::Delete));
                    return;
                }
                (property, numbers)
            }
        };
        opened.go_on(
            "material keys",
            EditOperation::SetNumbers {
                property,
                frame,
                numbers,
            },
        );
    }

    fn numbers(&self, property: MaterialProperty) -> Option<[f32; 3]> {
        let state = self.state.as_ref()?;
        state.numbers(self.key_property(property), state.frame)
    }

    const fn key_property(&self, property: MaterialProperty) -> KeyProperty {
        KeyProperty::Material {
            material: self.material,
            property,
        }
    }
}

/// What the movement that is played does.
fn animation(state: &EditState) -> Option<&PieceAnimation> {
    state.played().map(|(_, movement)| &movement.animation)
}
