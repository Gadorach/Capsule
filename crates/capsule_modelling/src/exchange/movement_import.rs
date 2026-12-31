use std::collections::BTreeMap;
use std::sync::Arc;

use capsule_model::animation::JointTracks;
use capsule_model::edit::MovementOwner;
use capsule_model::interchange::NamedScene;
use capsule_model::scene::PieceAnimation;
use capsule_model::skeleton::Joint;

use super::joint_pairs::JointPairs;
use super::known_names::KnownNames;
use super::names::movement_names;
use crate::document::{DocumentJoint, DocumentMovement};
use crate::movement::KeySelection;
use crate::operation::OperationRefusal;
use crate::session::{EditFailure, EditState, free_owner};
use crate::skeleton::JointPlace;

impl EditState {
    /// Gives the model the movements of a file, and plays the last one that is not as the model already has it.
    ///
    /// A movement that has the name of one of the model takes its place, whose joints that move as before are kept.
    ///
    /// # Errors
    /// Fails when the file has no movement, or none that moves a joint of the model.
    pub fn import_movements(&mut self, file: &NamedScene) -> Result<(), EditFailure> {
        if file.scene.pieces.iter().all(|piece| piece.animations.is_empty()) {
            return Err(OperationRefusal::EmptyFile.into());
        }
        let known = KnownNames::of(&self.document);
        let mut is_known = false;
        for (piece, names) in file.scene.pieces.iter().zip(&file.movements) {
            let mut parts: BTreeMap<usize, BTreeMap<usize, usize>> = BTreeMap::new();
            for joint in 0..piece.skeleton.joints.len() {
                if let Some((part, own)) = known.joint(file, piece.first_joint + joint) {
                    parts.entry(part).or_default().entry(own).or_insert(joint);
                }
            }
            for (animation, names) in piece.animations.iter().zip(names) {
                for (part, joints) in &parts {
                    let Some(own) = self.document.parts.get(*part).cloned() else {
                        continue;
                    };
                    let pairs = JointPairs {
                        part: &own,
                        piece,
                        joints: joints.clone(),
                    };
                    let joints = pairs.tracks(animation);
                    if !joints.is_empty() {
                        is_known = true;
                        self.take_movement(*part, names, joints, animation.length);
                    }
                }
            }
        }
        if is_known {
            Ok(())
        } else {
            Err(OperationRefusal::NoMovement.into())
        }
    }

    fn take_movement(
        &mut self,
        part: usize,
        names: &[String],
        joints: BTreeMap<usize, JointTracks>,
        length: f32,
    ) {
        let movements = self.document.movements.iter();
        let same = movements.zip(movement_names(&self.document.movements));
        let position = same.into_iter().position(|(movement, name)| {
            movement.owner.part() == part && !movement.is_removed && names.contains(&name)
        });
        let position = match position {
            Some(position) => {
                let own = &self.document.movements[position].animation;
                let rest = &self.document.parts[part].joints;
                let changed = changed(own, rest, joints, length);
                if changed == *own {
                    return;
                }
                Arc::make_mut(&mut self.document.movements[position]).animation = changed;
                position
            }
            None => {
                let near = MovementOwner::Part { part, index: 0 };
                let owner = free_owner(&self.document, near);
                self.document.movements.push(Arc::new(DocumentMovement {
                    // The last name is the one the player has given.
                    name: names.last().cloned(),
                    owner,
                    animation: PieceAnimation {
                        length,
                        joints,
                        ..PieceAnimation::default()
                    },
                    motion: DocumentMovement::unplayed(owner),
                    source: None,
                    is_removed: false,
                }));
                self.document.movements.len() - 1
            }
        };
        self.movement = Some(position);
        self.keys = KeySelection::default();
        self.frame = 0.0;
    }
}

/// A movement once its joints move as others, those that already do keeping their own keys.
fn changed(
    own: &PieceAnimation,
    rest: &[DocumentJoint],
    joints: BTreeMap<usize, JointTracks>,
    length: f32,
) -> PieceAnimation {
    // A movement of a single frame has no length in some programs.
    let is_as_long = (length - own.length).abs() <= 1.0;
    let mut changed = PieceAnimation {
        length: if is_as_long { own.length } else { length },
        ..own.clone()
    };
    // The programs leave out the joints that stay at rest.
    let still = JointTracks::default();
    let stays = |joint: &usize| {
        let place = rest.get(*joint).map(|joint| &joint.joint);
        joints.contains_key(joint) || place.is_some_and(|place| moves_alike(own, *joint, &still, place))
    };
    changed.joints.retain(|joint, _| stays(joint));
    changed.paths.retain(|joint, _| stays(joint));
    for (joint, tracks) in joints {
        let Some(place) = rest.get(joint).map(|joint| &joint.joint) else {
            continue;
        };
        if !moves_alike(own, joint, &tracks, place) {
            changed.paths.remove(&joint);
            changed.joints.insert(joint, tracks);
        }
    }
    changed
}

/// Whether some tracks move a joint as a movement does.
fn moves_alike(own: &PieceAnimation, joint: usize, tracks: &JointTracks, rest: &Joint) -> bool {
    let still = JointTracks::default();
    let before = own.joints.get(&joint).unwrap_or(&still);
    let path = own.paths.get(&joint);
    let place = |tracks: &JointTracks, frame: f32, rest: JointPlace| JointPlace {
        translation: tracks.translation.sample(frame, rest.translation),
        rotation: tracks.rotation.sample(frame, rest.rotation),
        scale: tracks.scale.sample(frame, rest.scale),
    };
    (0..=own.length.max(0.0) as u32).all(|frame| {
        let frame = frame as f32;
        let mut start = JointPlace::of(rest);
        let now = place(tracks, frame, start);
        start.translation = path
            .and_then(|path| path.place(frame))
            .unwrap_or(start.translation);
        now.is_near(&place(before, frame, start))
    })
}

#[cfg(test)]
mod tests {
    use capsule_model::animation::VectorTrack;
    use capsule_model::interchange::SceneFormat;
    use capsule_model::scene::BodyMotion;
    use capsule_model::source::SourceFile;
    use glam::Vec3;

    use super::*;
    use crate::document::testing::two_parts;
    use crate::movement::testing::sliding;

    fn state() -> EditState {
        let mut document = two_parts();
        document.movements.push(Arc::new(DocumentMovement {
            name: None,
            owner: MovementOwner::Part { part: 0, index: 0 },
            animation: sliding(),
            motion: BodyMotion::default(),
            source: None,
            is_removed: false,
        }));
        EditState {
            document,
            ..EditState::default()
        }
    }

    fn returned(state: &EditState) -> NamedScene {
        let file = state.document.write(SceneFormat::Glb).expect("a file");
        NamedScene::read(&SourceFile::alone(&file)).expect("a valid file")
    }

    #[test]
    fn a_movement_that_comes_back_as_it_left_keeps_its_keys() {
        let mut state = state();
        let file = returned(&state);
        state.import_movements(&file).expect("a movement");
        assert_eq!(state.document.movements.len(), 1);
        assert_eq!(state.document.movements[0].animation, sliding());
        assert_eq!(state.movement, None);
    }

    #[test]
    fn a_joint_that_stays_at_rest_keeps_its_keys_without_being_in_the_file() {
        let mut state = state();
        let animation = &mut Arc::make_mut(&mut state.document.movements[0]).animation;
        let mut still = animation.joints[&1].clone();
        for key in still.translation.axes.iter_mut().flat_map(|axis| &mut axis.keys) {
            key.value = 0.0;
        }
        animation.joints.insert(0, still);
        let before = animation.clone();
        let mut file = returned(&state);
        file.scene.pieces[0].animations[0].joints.remove(&0);
        state.import_movements(&file).expect("a movement");
        assert_eq!(state.document.movements[0].animation, before);
        file.scene.pieces[0].animations[0].joints.remove(&1);
        let removed = state.import_movements(&file);
        assert!(removed.is_err(), "{removed:?}");
    }

    #[test]
    fn a_movement_is_the_same_when_another_program_turns_the_joints() {
        let mut state = state();
        let mut file = returned(&state);
        let joints = &mut Arc::make_mut(&mut file.scene.pieces[0].skeleton).joints;
        joints[1].rotation = Vec3::new(0.4, -0.2, 1.0);
        state.import_movements(&file).expect("a movement");
        assert_eq!(state.document.movements[0].animation, sliding());

        // Something above the joints moves them all.
        let joints = &mut Arc::make_mut(&mut file.scene.pieces[0].skeleton).joints;
        joints[0].rotation = Vec3::Y * 0.5;
        joints[1].translation = Joint::rotation(joints[0].rotation).inverse() * joints[1].translation;
        let tracks = JointTracks {
            scale: VectorTrack::default(),
            ..file.scene.pieces[0].animations[0].joints[&1].clone()
        };
        file.scene.pieces[0].animations[0].joints.insert(1, tracks);
        file.movements[0][0] = vec!["jump".to_owned()];
        state.import_movements(&file).expect("a movement");
        let jump = &state.document.movements[1].animation;
        let place = |frame| jump.joints[&1].translation.sample(frame, Vec3::Y);
        let turned = Joint::rotation(Vec3::Y * 0.5) * (Vec3::X * 4.0) + Vec3::Y;
        assert!(place(5.0).abs_diff_eq(turned, 1e-3), "{}", place(5.0));
    }

    #[test]
    fn a_movement_changes_the_one_of_its_name_or_is_added() {
        let mut state = state();
        let mut file = returned(&state);
        let joints = &mut file.scene.pieces[0].animations[0].joints;
        let tracks = joints.values_mut().next().expect("a joint that moves");
        for key in &mut tracks.translation.axes[0].keys {
            key.value += 3.0;
        }
        state.import_movements(&file).expect("a movement");
        assert_eq!((state.document.movements.len(), state.movement), (1, Some(0)));
        assert_ne!(state.document.movements[0].animation, sliding());
        file.movements[0][0] = vec!["Armature|jump".to_owned(), "jump".to_owned()];
        state.import_movements(&file).expect("a movement");
        assert_eq!((state.document.movements.len(), state.movement), (2, Some(1)));
        assert_eq!(state.document.movements[1].name.as_deref(), Some("jump"));
        file.names.joints.clear();
        assert!(state.import_movements(&file).is_err());
    }
}
