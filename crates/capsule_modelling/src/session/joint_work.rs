use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use capsule_model::skeleton::Joint;

use super::{EditFailure, EditState};
use crate::document::{DocumentJoint, DocumentPart, ModelPose, PoseMoment};
use crate::mesh::EditMesh;
use crate::mesh::element::VertexWeights;
use crate::operation::OperationRefusal;
use crate::outline::{NodeSelection, OutlineNode};
use crate::skeleton::{JointPlace, JointPlacing, JointReach, JointTarget, carry, keep_movement, rest_places};
use crate::transform::TransformStep;

/// Moves, turns or resizes the joints that are selected.
pub(super) fn move_joints(
    state: &mut EditState,
    step: &TransformStep,
    reach: JointReach,
) -> Result<(), EditFailure> {
    for (part, chosen) in chosen_joints(state)? {
        let joints = &state.document.parts[part].joints;
        let places = rest_places(joints);
        // Those below another one that is selected follow it already.
        let is_first = |joint: &usize| {
            reach == JointReach::Alone || !above(joints, *joint).any(|above| chosen.contains(&above))
        };
        let there = joint_placement(state, part).inverse();
        let matrix = step.seen_from(there).matrix();
        let targets = chosen.iter().filter(|joint| is_first(joint));
        let targets = targets.map(|joint| (*joint, JointTarget::InPart(matrix * places[*joint])));
        place(state, part, &targets.collect(), reach)?;
    }
    Ok(())
}

/// Puts a joint somewhere from its parent.
pub(super) fn place_joint(
    state: &mut EditState,
    [part, joint]: [usize; 2],
    there: JointPlace,
    reach: JointReach,
) -> Result<(), EditFailure> {
    find(state, part, joint)?;
    place(
        state,
        part,
        &BTreeMap::from([(joint, JointTarget::FromParent(there))]),
        reach,
    )
}

/// Adds a joint below another one, at the same place, and chooses it.
pub(super) fn add_joint(state: &mut EditState, part: usize, parent: usize) -> Result<(), EditFailure> {
    let above = find(state, part, parent)?.joint.clone();
    let joints = &mut Arc::make_mut(&mut state.document.parts[part]).joints;
    let joint = joints.len();
    let mut added = Joint {
        parent: Some(parent),
        ..above
    };
    JointPlace::default().give(&mut added);
    joints.push(DocumentJoint {
        name: None,
        joint: added,
        is_hidden: false,
        faces_camera: false,
        is_removed: false,
    });
    state.nodes = NodeSelection::only(OutlineNode::Joint { part, joint });
    Ok(())
}

/// Takes the selected joints away, those above them taking what they carry.
pub(super) fn remove_joints(state: &mut EditState) -> Result<(), EditFailure> {
    let chosen = chosen_joints(state)?;
    let parts = &state.document.parts;
    let has_root = |(part, joints): (&usize, &BTreeSet<usize>)| {
        joints
            .iter()
            .any(|joint| parts[*part].joints[*joint].joint.parent.is_none())
    };
    if chosen.iter().any(has_root) {
        return Err(OperationRefusal::FirstJoint.into());
    }
    for (part, joints) in chosen {
        for joint in joints.into_iter().rev() {
            remove_joint(state, part, joint)?;
        }
    }
    state.nodes = NodeSelection::default();
    Ok(())
}

/// Gives a joint another parent, which has to come before it, without moving anything.
pub(super) fn set_parent(
    state: &mut EditState,
    [part, joint]: [usize; 2],
    parent: usize,
) -> Result<(), EditFailure> {
    find(state, part, parent)?;
    if find(state, part, joint)?.joint.parent.is_none() || parent >= joint {
        return Err(OperationRefusal::WrongParent.into());
    }
    change_parents(state, part, &BTreeMap::from([(joint, parent)]));
    Ok(())
}

fn remove_joint(state: &mut EditState, part: usize, joint: usize) -> Result<(), EditFailure> {
    let joints = &state.document.parts[part].joints;
    let Some(heir) = joints[joint].joint.parent else {
        return Err(OperationRefusal::FirstJoint.into());
    };
    let below = joints.iter().enumerate();
    let below = below.filter(|(_, below)| !below.is_removed && below.joint.parent == Some(joint));
    change_parents(state, part, &below.map(|(below, _)| (below, heir)).collect());
    let geometry = state.document.geometry(part)?;
    let [from, to] = [joint, heir].map(|joint| u16::try_from(joint).unwrap_or(u16::MAX));
    if geometry
        .vertices
        .values()
        .any(|vertex| vertex.weights.of_joint(from) > 0.0)
    {
        state.change_geometry(part, |mesh| {
            for vertex in mesh.vertices.values_mut() {
                let shares = vertex.weights.shares();
                let shares = shares.map(|(joint, share)| (if joint == from { to } else { joint }, share));
                vertex.weights = VertexWeights::of(shares).unwrap_or_default();
            }
            Ok::<_, EditFailure>(())
        })?;
    }
    for surface in &mut state.document.surfaces {
        if surface.part == part && surface.joint == joint {
            Arc::make_mut(surface).joint = heir;
        }
    }
    for movement in state
        .document
        .movements
        .iter_mut()
        .filter(|movement| movement.owner.part() == part)
    {
        let animation = &movement.animation;
        let names = animation.joints.contains_key(&joint)
            || animation.paths.contains_key(&joint)
            || animation.visibility.contains_key(&joint);
        if names {
            let animation = &mut Arc::make_mut(movement).animation;
            animation.joints.remove(&joint);
            animation.paths.remove(&joint);
            animation.visibility.remove(&joint);
        }
    }
    Arc::make_mut(&mut state.document.parts[part]).joints[joint].is_removed = true;
    Ok(())
}

/// Gives joints other parents, everything staying where it was at every moment.
fn change_parents(state: &mut EditState, part: usize, parents: &BTreeMap<usize, usize>) {
    let before = Arc::clone(&state.document.parts[part]);
    let places = rest_places(&before.joints);
    let mut joints = before.joints.clone();
    for (joint, parent) in parents {
        let own = &mut joints[*joint].joint;
        own.parent = Some(*parent);
        JointPlace::of(own)
            .moved_to(places[*parent].inverse() * places[*joint])
            .give(own);
    }
    let after = DocumentPart {
        joints,
        ..DocumentPart::clone(&before)
    };
    for movement in state
        .document
        .movements
        .iter_mut()
        .filter(|movement| movement.owner.part() == part)
    {
        let animation = &movement.animation;
        let moves =
            |joint: usize| animation.joints.contains_key(&joint) || animation.paths.contains_key(&joint);
        let changed = parents.keys().copied();
        let changed: Vec<_> = changed
            .filter(|joint| moves(*joint) || above(&before.joints, *joint).any(moves))
            .collect();
        for joint in changed {
            keep_movement(&mut Arc::make_mut(movement).animation, &before, &after, joint);
        }
    }
    state.document.parts[part] = Arc::new(after);
}

/// Puts some joints of a part where they have to be, with what follows them.
fn place(
    state: &mut EditState,
    part: usize,
    targets: &BTreeMap<usize, JointTarget>,
    reach: JointReach,
) -> Result<(), EditFailure> {
    let placing = JointPlacing::new(&state.document.parts[part].joints, targets, reach);
    let mut mesh = EditMesh::clone(&*state.document.geometry(part)?);
    if carry(&mut mesh, &placing.steps) {
        state.document.keep_geometry(part, Arc::new(mesh));
    }
    Arc::make_mut(&mut state.document.parts[part]).joints = placing.joints;
    Ok(())
}

/// Goes from the places of the joints of a part to those of the whole model, at rest.
pub(super) fn joint_placement(state: &EditState, part: usize) -> glam::Affine3A {
    let moment = PoseMoment {
        held: &state.held,
        ..PoseMoment::default()
    };
    let pose = ModelPose::new(&state.document, &moment);
    let there = pose.parts.get(part).and_then(|pose| pose.joints.first());
    let own = state
        .document
        .parts
        .get(part)
        .and_then(|part| part.joints.first());
    let own = own.map(|root| JointPlace::of(&root.joint).matrix());
    there
        .zip(own)
        .map_or(glam::Affine3A::IDENTITY, |(there, own)| *there * own.inverse())
}

/// The joints above another one, the nearest one first.
pub(super) fn above(joints: &[DocumentJoint], joint: usize) -> impl Iterator<Item = usize> {
    std::iter::successors(joints[joint].joint.parent, |above| joints[*above].joint.parent)
}

fn find(state: &EditState, part: usize, joint: usize) -> Result<&DocumentJoint, OperationRefusal> {
    let joint = state
        .document
        .parts
        .get(part)
        .and_then(|part| part.joints.get(joint));
    joint
        .filter(|joint| !joint.is_removed)
        .ok_or(OperationRefusal::NothingSelected)
}

/// The joints that are selected, by their parts.
pub(super) fn chosen_joints(state: &EditState) -> Result<BTreeMap<usize, BTreeSet<usize>>, OperationRefusal> {
    let mut parts: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
    for (part, joint) in state.nodes.joints() {
        if find(state, part, joint).is_ok() {
            parts.entry(part).or_default().insert(joint);
        }
    }
    if parts.is_empty() {
        return Err(OperationRefusal::NothingSelected);
    }
    Ok(parts)
}

#[cfg(test)]
mod tests {
    use capsule_model::animation::{Interpolation, JointTracks, Keyframe};
    use capsule_model::edit::MovementOwner;
    use capsule_model::scene::{BodyMotion, PieceAnimation};
    use glam::Vec3;

    use super::*;
    use crate::document::testing::two_parts;
    use crate::document::{DocumentMovement, ModelAssembly};
    use crate::sight::PosedSurfaces;

    const JOINT: OutlineNode = OutlineNode::Joint { part: 0, joint: 1 };

    /// Two parts, the first joint of the first one going along X in a movement.
    fn state() -> EditState {
        let mut document = two_parts();
        let key = |frame, value| Keyframe {
            frame,
            value,
            arriving: 0.0,
            leaving: 0.0,
            interpolation: Interpolation::Linear,
        };
        let mut tracks = JointTracks::default();
        tracks.translation.axes[0].keys = vec![key(0.0, 0.0), key(2.0, 4.0)];
        document.movements.push(Arc::new(DocumentMovement {
            name: None,
            owner: MovementOwner::Part { part: 0, index: 0 },
            animation: PieceAnimation {
                length: 2.0,
                joints: BTreeMap::from([(1, tracks)]),
                ..PieceAnimation::default()
            },
            motion: BodyMotion::default(),
            source: None,
            is_removed: false,
        }));
        EditState {
            document,
            nodes: NodeSelection::only(JOINT),
            ..EditState::default()
        }
    }

    /// The first vertex of the first surface at a moment.
    fn corner(state: &EditState, movement: Option<(usize, f32)>) -> Vec3 {
        let mut assembly = ModelAssembly::default();
        assembly.follow(&state.document).expect("a model");
        let moment = PoseMoment {
            movement,
            ..PoseMoment::default()
        };
        let pose = ModelPose::new(&state.document, &moment);
        PosedSurfaces::new(&state.document, &assembly.meshes, &pose).places[0][0]
    }

    fn lift() -> TransformStep {
        TransformStep {
            translation: Vec3::Z,
            ..TransformStep::default()
        }
    }

    #[test]
    fn what_a_joint_carries_follows_it() {
        let mut state = state();
        move_joints(&mut state, &lift(), JointReach::Branch).expect("a joint");
        assert_eq!(corner(&state, None), Vec3::Z);
        assert_eq!(corner(&state, Some((0, 1.0))), Vec3::new(2.0, 0.0, 1.0));
    }

    #[test]
    fn a_joint_that_goes_alone_leaves_the_surfaces_at_rest() {
        let mut state = state();
        move_joints(&mut state, &lift(), JointReach::Alone).expect("a joint");
        assert_eq!(corner(&state, None), Vec3::ZERO);
        assert_eq!(
            state.document.parts[0].joints[1].joint.translation,
            Vec3::new(0.0, 1.0, 1.0)
        );
        assert!(state.document.parts[0].geometry.is_none());
    }

    #[test]
    fn a_joint_that_leaves_gives_what_it_carries_to_the_one_above() {
        let mut state = state();
        remove_joints(&mut state).expect("a joint");
        let document = &state.document;
        assert!(document.parts[0].joints[1].is_removed && state.nodes.is_empty());
        assert_eq!((document.surfaces[0].joint, document.surfaces[2].joint), (0, 1));
        assert_eq!(document.mesh(0).expect("a surface").vertices[0].joints[0], 0);
        assert_eq!(corner(&state, None), Vec3::ZERO);
        assert!(document.movements[0].animation.joints.is_empty());
        state.nodes = NodeSelection::only(OutlineNode::Joint { part: 0, joint: 0 });
        assert_eq!(
            remove_joints(&mut state),
            Err(OperationRefusal::FirstJoint.into())
        );
    }

    #[test]
    fn a_joint_that_is_added_changes_nothing_until_it_carries_something() {
        let mut state = state();
        add_joint(&mut state, 0, 1).expect("a joint");
        assert_eq!(
            state.nodes.active(),
            Some(OutlineNode::Joint { part: 0, joint: 2 })
        );
        assert_eq!(corner(&state, Some((0, 1.0))), Vec3::X * 2.0);
        let added = &state.document.parts[0].joints[2].joint;
        assert_eq!((added.parent, added.translation), (Some(1), Vec3::ZERO));
        move_joints(&mut state, &lift(), JointReach::Branch).expect("a joint");
        assert!(state.document.parts[0].geometry.is_none());
    }

    #[test]
    fn a_joint_with_another_parent_goes_on_as_it_did() {
        let mut state = state();
        add_joint(&mut state, 0, 1).expect("a joint");
        set_parent(&mut state, [0, 2], 0).expect("a parent");
        let joint = &state.document.parts[0].joints[2].joint;
        assert_eq!((joint.parent, joint.translation), (Some(0), Vec3::Y));
        assert!(state.document.movements[0].animation.joints.contains_key(&2));
        assert_eq!(
            set_parent(&mut state, [0, 1], 2),
            Err(OperationRefusal::WrongParent.into())
        );
        assert_eq!(
            set_parent(&mut state, [0, 0], 0),
            Err(OperationRefusal::WrongParent.into())
        );
    }

    #[test]
    fn numbers_place_a_joint_from_its_parent() {
        let mut state = state();
        let there = JointPlace {
            translation: Vec3::new(3.0, 1.0, 0.0),
            ..JointPlace::default()
        };
        place_joint(&mut state, [0, 1], there, JointReach::Branch).expect("a joint");
        assert_eq!(corner(&state, None), Vec3::X * 3.0);
        let joint = JointPlace::of(&state.document.parts[0].joints[1].joint);
        assert_eq!(joint, there);
    }
}
