use std::sync::Arc;

use capsule_model::animation::ClipKey;
use capsule_model::edit::MovementOwner;
use capsule_model::scene::PieceAnimation;

use super::movement_work::{movement_mut, numbers_at, place_at};
use super::{EditFailure, EditState};
use crate::document::{DocumentMovement, ModelDocument};
use crate::movement::{KeyClipboard, KeyPlace, KeyProperty, KeySelection, KeyTarget, KeyTrack, close_track};
use crate::operation::OperationRefusal;
use crate::skeleton::JointPlace;

/// Frames of a movement that has just been added.
const NEW_LENGTH: f32 = 60.0;

impl EditState {
    /// Where a joint is from its parent at the moment of the movement, if one that moves its part is played.
    #[must_use]
    pub fn played_place(&self, part: usize, joint: usize) -> Option<JointPlace> {
        let (_, movement) = self
            .played()
            .filter(|(_, movement)| movement.owner.part() == part)?;
        let own = self.document.parts.get(part)?.joints.get(joint)?;
        Some(place_at(&movement.animation, own, joint, self.frame))
    }

    /// The numbers of something at a frame of the movement that is played, those that it does not have being 0.
    #[must_use]
    pub fn numbers(&self, property: KeyProperty, frame: f32) -> Option<[f32; 3]> {
        numbers_at(self, property, frame)
    }

    /// What the chosen keys change and the numbers they give, when they give the same ones to everything they change.
    #[must_use]
    pub fn chosen_numbers(&self) -> Option<(KeyProperty, [f32; 3])> {
        let changes = self.keys.changes();
        let (first, moment) = *changes.first()?;
        let numbers = self.numbers(first, moment.0)?;
        let is_whole = first.has_whole_keys();
        let is_same = changes.iter().all(|(property, moment)| {
            let is_alike = property.of(first.owner()) == Some(first);
            is_alike && (!is_whole || self.numbers(*property, moment.0) == Some(numbers))
        });
        let has_same = |key: &KeyPlace| {
            let own = self.numbers(key.track.property, key.moment.0);
            own.is_some_and(|own| own[key.track.axis] == numbers[key.track.axis])
        };
        let is_same = is_same && (is_whole || self.keys.keys.iter().all(has_same));
        is_same.then_some((first, numbers))
    }

    /// The keys between two frames that give a joint or a material the numbers that something has at the first one.
    #[must_use]
    pub fn keys_like(&self, property: KeyProperty, [first, last]: [f32; 2]) -> KeySelection {
        let Some((_, movement)) = self.played() else {
            return KeySelection::default();
        };
        let numbers = self.numbers(property, first);
        KeySelection::of(&movement.animation, |key| {
            let own = key.track.property;
            let is_alike = own.of(property.owner()) == Some(property);
            let is_between = (first..=last).contains(&key.moment.0);
            is_alike && is_between && self.numbers(own, key.moment.0) == numbers
        })
    }

    /// Adds a movement of a part, which starts as a copy of the one that is played or without any key, and plays it.
    pub fn add_movement(&mut self, part: usize, is_copy: bool) {
        let copied = self.played().filter(|_| is_copy);
        let owner = copied.map_or(MovementOwner::Part { part, index: 0 }, |(_, movement)| {
            movement.owner
        });
        let animation = copied.map(|(_, movement)| movement.animation.clone());
        let changes_materials = animation.as_ref().is_some_and(|own| !own.materials.is_empty());
        let owner = if changes_materials {
            // The file of the movements of a body has nothing for the materials.
            free_part_owner(&self.document, owner)
        } else {
            free_owner(&self.document, owner)
        };
        let motion = copied.map_or(DocumentMovement::unplayed(owner), |(_, movement)| movement.motion);
        let movement = DocumentMovement {
            name: None,
            owner,
            animation: animation.unwrap_or_else(|| PieceAnimation {
                length: NEW_LENGTH,
                ..PieceAnimation::default()
            }),
            motion,
            source: copied.map(|(_, movement)| movement.source.unwrap_or(movement.owner)),
            is_removed: false,
        };
        self.movement = Some(self.document.movements.len());
        self.keys = KeySelection::default();
        self.document.movements.push(Arc::new(movement));
    }

    /// Takes the movement that is played away, the model going back to its rest.
    pub fn remove_movement(&mut self) {
        let played = self.played().map(|(movement, _)| movement);
        if let Some(movement) = played.and_then(|movement| self.document.movements.get_mut(movement)) {
            Arc::make_mut(movement).is_removed = true;
        }
        self.movement = None;
        self.keys = KeySelection::default();
    }

    /// Changes how long the movement that is played is, in frames.
    pub fn set_length(&mut self, length: f32) {
        if let Ok(animation) = movement_mut(self) {
            animation.length = length.max(1.0);
        }
    }

    /// Makes the movement that is played end as it starts, so that it can start again without a jump.
    pub fn close_movement(&mut self) {
        let Ok(animation) = movement_mut(self) else {
            return;
        };
        let length = animation.length;
        for track in KeyTrack::all(animation).collect::<Vec<_>>() {
            if let Some(keys) = track.made_in(animation) {
                close_track(keys, length, track.property.is_angle());
            }
        }
    }

    /// Copies the keys that are chosen.
    #[must_use]
    pub fn copied_keys(&self) -> Option<KeyClipboard> {
        let (_, movement) = self.played()?;
        let materials = self.document.materials_of(movement.owner.part());
        Some(KeyClipboard::copy(&movement.animation, &self.keys, materials))
    }

    /// Puts keys that have been copied in the movement that is played, from the frame it is at, and chooses them.
    ///
    /// When a chosen key is at this frame, they are put from the first of the chosen ones.
    /// Those of a single joint go to the one that is chosen last, and those of a single material as well.
    /// Those of the materials of another part go to the ones at the same places in this one.
    pub fn paste_keys(&mut self, copied: &KeyClipboard) {
        let Some((movement, played)) = self.played() else {
            return;
        };
        let owner = played.owner;
        let active = self.nodes.active();
        let target = KeyTarget {
            owner: active.and_then(|node| node.key_owner(&self.document, owner.part())),
            ..KeyTarget::part(&self.document, owner.part())
        };
        let frame = self.pasting_frame();
        let copied = match owner {
            MovementOwner::Part { .. } => copied.clone(),
            MovementOwner::Body(_) => copied.of_joints(),
        };
        self.keys = paste_in(&mut self.document, movement, &copied, (frame, &target));
    }

    /// The frame at which the first key that is pasted goes.
    fn pasting_frame(&self) -> f32 {
        let chosen = || self.keys.keys.iter().map(|key| key.moment);
        let is_there = chosen().any(|moment| moment.is_at(self.frame));
        let first = chosen().min().filter(|_| is_there);
        first.map_or_else(|| self.frame.round(), |first| first.0)
    }

    /// Copies the keys that are chosen to the same frames of the same movement of the other parts that are selected.
    ///
    /// # Errors
    /// Fails when no key is chosen, or when no other part that is selected has this movement and what takes the keys.
    pub fn spread_keys(&mut self) -> Result<(), EditFailure> {
        let (_, movement) = self.played().ok_or(OperationRefusal::NoMovement)?;
        let owner = movement.owner;
        let copied = self.copied_keys().unwrap_or_default();
        let start = copied.start().ok_or(OperationRefusal::NoKey)?;
        let parts = self.nodes.parts(&self.document);
        let mut is_done = false;
        for part in parts.into_iter().filter(|part| *part != owner.part()) {
            let wanted = match owner {
                MovementOwner::Part { index, .. } => MovementOwner::Part { part, index },
                // The movements of a body are not those of the other parts.
                MovementOwner::Body(_) => break,
            };
            let mut movements = self.document.movements.iter();
            let movement = movements.position(|own| own.owner == wanted && !own.is_removed);
            if let Some(movement) = movement {
                let target = KeyTarget::part(&self.document, part);
                let pasted = paste_in(&mut self.document, movement, &copied, (start, &target));
                is_done |= !pasted.keys.is_empty();
            }
        }
        is_done
            .then_some(())
            .ok_or_else(|| OperationRefusal::NothingSelected.into())
    }
}

/// Puts copied keys in a movement from a frame, and tells which ones they are there.
fn paste_in(
    document: &mut ModelDocument,
    movement: usize,
    copied: &KeyClipboard,
    (frame, target): (f32, &KeyTarget),
) -> KeySelection {
    // The materials are shared with the document, which is changed apart.
    let materials = document.clone();
    let Some(movement) = document.movements.get_mut(movement) else {
        return KeySelection::default();
    };
    let animation = &mut Arc::make_mut(movement).animation;
    copied.paste(animation, frame, target, |material, layer| {
        materials.placement_at_rest(material, layer)
    })
}

/// The first place that no movement has, next to another one, those of a body staying in its file.
pub(crate) fn free_owner(document: &ModelDocument, near: MovementOwner) -> MovementOwner {
    let owners = || document.movements.iter().map(|movement| movement.owner);
    let body = match near {
        MovementOwner::Body(key) => Some(key),
        MovementOwner::Part { part: 0, .. } => owners().find_map(|owner| match owner {
            MovementOwner::Body(key) => Some(key),
            MovementOwner::Part { .. } => None,
        }),
        MovementOwner::Part { .. } => None,
    };
    let is_free = |wanted: &MovementOwner| owners().all(|owner| owner != *wanted);
    let in_body = body.and_then(|key| {
        let groups = (key.group..=u8::MAX).chain(0..key.group);
        let mut keys = groups.flat_map(|group| (0..=u8::MAX).map(move |index| ClipKey { group, index }));
        keys.by_ref().map(MovementOwner::Body).find(is_free)
    });
    in_body.unwrap_or_else(|| free_part_owner(document, near))
}

/// The first place that no movement has among those of the file of the model, next to another one.
fn free_part_owner(document: &ModelDocument, near: MovementOwner) -> MovementOwner {
    let part = near.part();
    let owners = (0..).map(|index| MovementOwner::Part { part, index });
    let mut owners = owners.filter(|wanted| document.movements.iter().all(|own| own.owner != *wanted));
    owners.next().unwrap_or(near)
}

#[cfg(test)]
mod tests {
    use capsule_model::scene::{BodyMotion, RootMotion};

    use super::*;
    use crate::document::testing::two_parts;
    use crate::movement::Moment;
    use crate::movement::testing::{coloured, sliding};
    use crate::outline::{NodeSelection, OutlineNode};

    fn movement(owner: MovementOwner) -> Arc<DocumentMovement> {
        Arc::new(DocumentMovement {
            name: None,
            owner,
            animation: sliding(),
            motion: BodyMotion {
                root: RootMotion::Travel,
                size: 2.0,
            },
            source: None,
            is_removed: false,
        })
    }

    fn owners(state: &EditState) -> Vec<MovementOwner> {
        state
            .document
            .movements
            .iter()
            .map(|movement| movement.owner)
            .collect()
    }

    #[test]
    fn a_movement_takes_the_first_free_place() {
        let mut state = EditState {
            document: two_parts(),
            ..EditState::default()
        };
        let body = |index| MovementOwner::Body(ClipKey { group: 2, index });
        state.add_movement(1, false);
        state.document.movements.push(movement(body(0)));
        state.add_movement(0, false);
        state.add_movement(0, true);
        let roots = state
            .document
            .movements
            .iter()
            .map(|movement| movement.motion.root);
        let copied = RootMotion::Travel;
        assert_eq!(
            roots.collect::<Vec<_>>(),
            [RootMotion::Whole, copied, RootMotion::Still, RootMotion::Still]
        );
        let part = |index| MovementOwner::Part { part: 1, index };
        assert_eq!(owners(&state), [part(0), body(0), body(1), body(2)]);
        state.movement = Some(0);
        state.add_movement(0, true);
        assert_eq!(owners(&state)[4], part(1));
        assert_eq!(state.played().map(|(position, _)| position), Some(4));
        state.remove_movement();
        assert_eq!(state.played().map(|(position, _)| position), None);
        assert!(state.document.movements[4].is_removed);
    }

    #[test]
    fn copied_keys_go_to_the_joint_that_is_chosen() {
        let mut document = two_parts();
        document
            .movements
            .push(movement(MovementOwner::Part { part: 0, index: 0 }));
        let mut state = EditState {
            document,
            movement: Some(0),
            nodes: NodeSelection::only(OutlineNode::Joint { part: 0, joint: 0 }),
            frame: 7.0,
            ..EditState::default()
        };
        let animation = &state.document.movements[0].animation;
        state.keys = KeySelection::of(animation, |key| key.moment > Moment(1.0));
        let copied = state.copied_keys().expect("a movement");
        state.paste_keys(&copied);
        assert_eq!(state.keys.keys.len(), 2);
        let animation = &state.document.movements[0].animation;
        assert_eq!(animation.joints[&0].translation.axes[0].keys[1].frame, 12.0);
        assert_eq!(animation.length, 12.0);
        state.close_movement();
        let animation = &state.document.movements[0].animation;
        assert_eq!(animation.joints[&1].translation.axes[0].sample(12.0), Some(0.0));
        state.set_length(0.0);
        assert_eq!(state.document.movements[0].animation.length, 1.0);
    }

    #[test]
    fn a_movement_that_changes_materials_stays_in_the_file_of_the_model() {
        let own = MovementOwner::Part { part: 0, index: 0 };
        let mut state = EditState {
            document: two_parts(),
            movement: Some(1),
            frame: 2.0,
            ..EditState::default()
        };
        let body = MovementOwner::Body(ClipKey { group: 2, index: 0 });
        state.document.movements.push(movement(body));
        state.document.movements.push(movement(own));
        Arc::make_mut(&mut state.document.movements[1]).animation = coloured();
        state.add_movement(0, true);
        assert_eq!(owners(&state)[2], MovementOwner::Part { part: 0, index: 1 });
        state.close_movement();
        let copy = &state.document.movements[2].animation;
        assert_eq!(copy.materials[0].diffuse.channels.axes[0].sample(10.0), Some(0.0));
        state.keys = KeySelection::of(copy, |_| true);
        let copied = state.copied_keys().expect("a movement");
        state.movement = Some(0);
        state.paste_keys(&copied);
        assert!(state.document.movements[0].animation.materials.is_empty());
        assert!(state.keys.keys.is_empty());
    }

    /// The two parts, each with a material of its own and a movement, the one of the first part being coloured.
    fn two_colours() -> EditState {
        let mut document = two_parts();
        document.own_material(2);
        for (part, animation) in [(0, coloured()), (1, sliding())] {
            let owner = MovementOwner::Part { part, index: 0 };
            document.movements.push(Arc::new(DocumentMovement {
                animation,
                ..DocumentMovement::clone(&movement(owner))
            }));
        }
        let animation = &document.movements[0].animation;
        EditState {
            keys: KeySelection::of(animation, |key| key.moment == Moment(5.0)),
            document,
            movement: Some(0),
            ..EditState::default()
        }
    }

    #[test]
    fn copied_keys_go_to_the_material_of_another_part() {
        let mut state = two_colours();
        let copied = state.copied_keys().expect("a movement");
        state.movement = Some(1);
        state.frame = 3.0;
        state.paste_keys(&copied);
        let materials = &state.document.movements[1].animation.materials;
        assert_eq!(materials.iter().map(|own| own.material).collect::<Vec<_>>(), [1]);
        let moments = |state: &EditState| {
            let changes = state.keys.changes().into_iter();
            changes.map(|(_, moment)| moment).collect::<Vec<_>>()
        };
        assert_eq!(moments(&state), [Moment(3.0)]);

        // The last of the chosen keys is at the frame that is shown.
        let animation = &state.document.movements[1].animation;
        state.keys = KeySelection::of(animation, |_| true);
        state.frame = 10.0;
        state.paste_keys(&copied);
        assert_eq!(moments(&state), [Moment(0.0)]);
    }

    #[test]
    fn chosen_keys_go_to_every_part_that_is_selected() {
        let mut state = two_colours();
        let chosen = state.keys.clone();
        assert_eq!(state.spread_keys(), Err(OperationRefusal::NothingSelected.into()));
        state.nodes = NodeSelection::only(OutlineNode::Part(0));
        state.nodes.add(OutlineNode::Surface(2));
        assert_eq!(state.spread_keys(), Ok(()));
        assert_eq!((state.movement, &state.keys), (Some(0), &chosen));
        let other = &state.document.movements[1].animation;
        let colours = other.materials.iter().map(|own| {
            let axes = own.diffuse.channels.axes.each_ref();
            let keys = axes.map(|axis| axis.keys.iter().map(|key| (key.frame, key.value)).collect());
            (own.material, keys)
        });
        let given: [Vec<_>; 3] = [0; 3].map(|_| vec![(5.0, 1.0)]);
        assert_eq!(colours.collect::<Vec<_>>(), [(1, given)]);
        state.keys = KeySelection::default();
        assert_eq!(state.spread_keys(), Err(OperationRefusal::NoKey.into()));
        state.movement = None;
        assert_eq!(state.spread_keys(), Err(OperationRefusal::NoMovement.into()));
    }
}
