use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use capsule_model::animation::{ChannelKind, JointChannel};
use capsule_model::edit::MovementOwner;
use capsule_model::scene::{MaterialAnimation, MaterialProperty, PieceAnimation, PieceMoment};
use glam::Affine3A;

use super::joint_work::{above, chosen_joints};
use super::{EditFailure, EditState};
use crate::document::{DocumentJoint, DocumentMovement, ModelDocument, ModelPose, PoseMoment};
use crate::movement::{
    KeyEdit, KeyKind, KeyOwner, KeyPlace, KeyProperty, KeySelection, KeyTrack, Moment, align_tracks,
    line_key, put_key,
};
use crate::operation::OperationRefusal;
use crate::skeleton::JointPlace;
use crate::transform::TransformStep;

/// Moves, turns or resizes the joints that are selected at a frame of the movement, which gets keys there.
pub(super) fn pose_joints(
    state: &mut EditState,
    frame: f32,
    step: &TransformStep,
) -> Result<(), EditFailure> {
    let (part, joints) = moved_joints(state)?;
    let own = Arc::clone(&state.document.parts[part]);
    let (_, movement) = state.played().ok_or(OperationRefusal::NoMovement)?;
    let animation = &movement.animation;
    let moment = PieceMoment {
        animation: Some((animation, frame)),
        motion: movement.motion,
        ..PieceMoment::default()
    };
    let places = own.piece(0).pose(&moment).joints;
    let there = placement_at(state, part, frame, &places);
    let matrix = step.seen_from(there.inverse()).matrix();
    let mut keys = Vec::new();
    // Those below another one that is selected follow it already.
    let is_first = |joint: &usize| !above(&own.joints, *joint).any(|above| joints.contains(&above));
    for joint in joints.iter().copied().filter(is_first) {
        let parent = own.joints[joint].joint.parent;
        let parent = parent.map_or(Affine3A::IDENTITY, |parent| places[parent]);
        let mut old = place_at(animation, &own.joints[joint], joint, frame);
        // The game shows some places in the size of the body.
        old.translation *= movement.motion.reach_in(animation, joint);
        // A root that the game leaves at rest is moved from where its keys put it.
        let new = old.moved_to(parent.inverse() * matrix * parent * old.matrix());
        for kind in ChannelKind::ALL {
            let is_same = JointChannel::of(kind).all(|channel| new.value(channel) == old.value(channel));
            if !is_same {
                let reach = match kind {
                    ChannelKind::Position => movement.motion.reach(joint),
                    ChannelKind::Rotation | ChannelKind::Size => 1.0,
                };
                let channels = JointChannel::of(kind);
                keys.extend(channels.map(|channel| (track_of(joint, channel), new.value(channel) / reach)));
            }
        }
    }
    put_keys(state, frame, keys)
}

/// Puts a joint somewhere from its parent at a frame of the movement, which gets keys for what changes.
pub(super) fn pose_joint(
    state: &mut EditState,
    joint: usize,
    frame: f32,
    place: &JointPlace,
) -> Result<(), EditFailure> {
    let (_, movement) = state.played().ok_or(OperationRefusal::NoMovement)?;
    let own = state.document.parts.get(movement.owner.part());
    let own = own
        .and_then(|part| part.joints.get(joint))
        .ok_or(OperationRefusal::NothingSelected)?;
    let old = place_at(&movement.animation, own, joint, frame);
    let changed = JointChannel::all().filter(|channel| place.value(*channel) != old.value(*channel));
    let keys = changed
        .map(|channel| (track_of(joint, channel), place.value(channel)))
        .collect();
    put_keys(state, frame, keys)
}

/// Keeps how the selected joints and materials are at a frame of the movement.
pub(super) fn insert_keys(state: &mut EditState, frame: f32, kind: KeyKind) -> Result<(), EditFailure> {
    let (_, movement) = state.played().ok_or(OperationRefusal::NoMovement)?;
    let owners = |part: usize| state.nodes.key_owners(&state.document, part);
    if (0..state.document.parts.len()).all(|part| owners(part).is_empty()) {
        return Err(OperationRefusal::NothingSelected.into());
    }
    let owners = owners(movement.owner.part());
    if owners.is_empty() {
        return Err(OperationRefusal::NoMovement.into());
    }
    let properties = owners
        .iter()
        .flat_map(|owner| kept_properties(state, movement, *owner, kind));
    let keys = properties.filter_map(|property| {
        let numbers = numbers_at(state, property, frame)?;
        Some(property.tracks().map(move |track| (track, numbers[track.axis])))
    });
    let keys: Vec<_> = keys.flatten().collect();
    if keys.is_empty() {
        return Err(OperationRefusal::NothingSelected.into());
    }
    put_keys(state, frame, keys)
}

/// What a movement keeps of a joint or of a material.
fn kept_properties(
    state: &EditState,
    movement: &DocumentMovement,
    owner: KeyOwner,
    kind: KeyKind,
) -> Vec<KeyProperty> {
    match (owner, kind) {
        (KeyOwner::Joint(joint), KeyKind::All) => ChannelKind::ALL
            .map(|kind| KeyProperty::Joint { joint, kind })
            .into(),
        (KeyOwner::Joint(joint), KeyKind::Joint(kind)) => vec![KeyProperty::Joint { joint, kind }],
        (KeyOwner::Material(material), KeyKind::All) => {
            let changed = movement.animation.material(material).into_iter();
            let changed = changed.flat_map(MaterialAnimation::properties);
            let properties: BTreeSet<_> = MaterialProperty::OWN.into_iter().chain(changed).collect();
            let properties = properties.into_iter();
            properties
                .map(|property| KeyProperty::Material { material, property })
                .collect()
        }
        (KeyOwner::Material(material), KeyKind::Material(property)) => {
            let is_there = match property {
                MaterialProperty::Layer { layer, .. } => {
                    let own = state.document.materials.get(material);
                    own.is_some_and(|own| layer < own.material.layers.len())
                }
                MaterialProperty::Diffuse
                | MaterialProperty::Ambient
                | MaterialProperty::Specular
                | MaterialProperty::Transparency => true,
            };
            let property = is_there.then_some(KeyProperty::Material { material, property });
            property.into_iter().collect()
        }
        (KeyOwner::Joint(_), KeyKind::Material(_)) | (KeyOwner::Material(_), KeyKind::Joint(_)) => Vec::new(),
    }
}

/// Gives something numbers at a frame of the movement, which gets keys for those that change.
///
/// The numbers of a material that go together get theirs together.
pub(super) fn set_numbers(
    state: &mut EditState,
    property: KeyProperty,
    frame: f32,
    numbers: [f32; 3],
) -> Result<(), EditFailure> {
    let old = numbers_at(state, property, frame).ok_or(OperationRefusal::NoMovement)?;
    let changed = property
        .tracks()
        .filter(|track| property.has_whole_keys() || numbers[track.axis] != old[track.axis]);
    let keys = changed.map(|track| (track, numbers[track.axis])).collect();
    put_keys(state, frame, keys)
}

/// Gives the keys that are chosen the same numbers.
///
/// The numbers of a material that go together get theirs together.
pub(super) fn set_keys(state: &mut EditState, numbers: [f32; 3]) -> Result<(), EditFailure> {
    if state.keys.keys.is_empty() {
        return Err(OperationRefusal::NoKey.into());
    }
    let mut chosen = std::mem::take(&mut state.keys);
    for (property, moment) in chosen.changes() {
        let tracks = property.tracks();
        let changed = tracks.filter(|track| {
            let track = *track;
            property.has_whole_keys() || chosen.keys.contains(&KeyPlace { track, moment })
        });
        let keys = changed.map(|track| (track, numbers[track.axis])).collect();
        put_keys(state, moment.0, keys)?;
        chosen.keys.append(&mut state.keys.keys);
    }
    state.keys = chosen;
    Ok(())
}

/// The numbers of something at a frame of the movement, those that it does not have being 0.
pub(super) fn numbers_at(state: &EditState, property: KeyProperty, frame: f32) -> Option<[f32; 3]> {
    let (_, movement) = state.played()?;
    let animation = &movement.animation;
    match property {
        KeyProperty::Joint { joint, kind } => {
            let part = state.document.parts.get(movement.owner.part())?;
            let place = place_at(animation, part.joints.get(joint)?, joint, frame);
            let mut numbers = [0.0; 3];
            for channel in JointChannel::of(kind) {
                numbers[channel.axis] = place.value(channel);
            }
            Some(numbers)
        }
        KeyProperty::Material { material, property } => {
            let rest = &state.document.materials.get(material)?.material;
            let mut changed = animation.material(material).cloned().unwrap_or_default();
            if let MaterialProperty::Layer { layer, .. } = property {
                changed.layer_mut(layer, state.document.placement_at_rest(material, layer)?);
            }
            Some(changed.numbers(property, frame, rest))
        }
    }
}

/// Does something to the keys that are chosen.
pub(super) fn edit_keys(state: &mut EditState, edit: KeyEdit) -> Result<(), EditFailure> {
    if state.keys.keys.is_empty() {
        return Err(OperationRefusal::NoKey.into());
    }
    let chosen = std::mem::take(&mut state.keys);
    state.keys = edit.apply(movement_mut(state)?, &chosen);
    Ok(())
}

/// Puts keys at a frame, and chooses them.
fn put_keys(state: &mut EditState, frame: f32, keys: Vec<(KeyTrack, f32)>) -> Result<(), EditFailure> {
    let (_, movement) = state.played().ok_or(OperationRefusal::NoMovement)?;
    let changes_materials = keys
        .iter()
        .any(|(track, _)| matches!(track.property, KeyProperty::Material { .. }));
    if changes_materials && matches!(movement.owner, MovementOwner::Body(_)) {
        return Err(OperationRefusal::JointsOnly.into());
    }
    // The materials are shared with the document, which is changed apart.
    let document = state.document.clone();
    let animation = movement_mut(state)?;
    animation.length = animation.length.max(frame);
    let properties: BTreeSet<_> = keys.iter().map(|(track, _)| track.property).collect();
    for property in properties {
        make_room(animation, &document, property);
    }
    let mut chosen = BTreeSet::new();
    for (track, value) in keys {
        if let Some(keys) = track.made_in(animation) {
            put_key(keys, frame, value);
            chosen.insert(KeyPlace {
                track,
                moment: Moment(frame),
            });
        }
    }
    state.keys = KeySelection { keys: chosen };
    Ok(())
}

/// Makes a movement ready to have keys for something, without changing what it does.
fn make_room(animation: &mut PieceAnimation, document: &ModelDocument, property: KeyProperty) {
    let (material, changed) = match property {
        KeyProperty::Joint { joint, kind } => {
            if kind == ChannelKind::Position {
                leave_path(animation, joint);
            }
            return;
        }
        KeyProperty::Material { material, property } => (material, property),
    };
    let own = animation.material_mut(material);
    if let MaterialProperty::Layer { layer, .. } = changed
        && let Some(placement) = document.placement_at_rest(material, layer)
    {
        own.layer_mut(layer, placement);
    }
    if let Some(rest) = document.materials.get(material) {
        let rest = changed.at_rest(&rest.material, own);
        align_tracks(changed.tracks_mut(own), &rest);
    }
}

/// The track of a number of a joint.
const fn track_of(joint: usize, channel: JointChannel) -> KeyTrack {
    let kind = channel.kind;
    KeyTrack {
        property: KeyProperty::Joint { joint, kind },
        axis: channel.axis,
    }
}

/// Makes keys of the curve that a joint follows, one for each frame, as a key would hide the whole of it.
fn leave_path(animation: &mut PieceAnimation, joint: usize) {
    let Some(path) = animation.paths.remove(&joint) else {
        return;
    };
    let tracks = animation.joints.entry(joint).or_default();
    for (axis, track) in tracks.translation.axes.iter_mut().enumerate() {
        if track.keys.is_empty() {
            let frames = (0..=animation.length.ceil() as u32).map(|frame| frame as f32);
            let keys = frames.filter_map(|frame| Some(line_key(frame, path.place(frame)?[axis])));
            track.keys = keys.collect();
        }
    }
}

/// Where a joint is from its parent at a frame.
pub(super) fn place_at(
    animation: &PieceAnimation,
    joint: &DocumentJoint,
    position: usize,
    frame: f32,
) -> JointPlace {
    let mut place = JointPlace::of(&joint.joint);
    place.translation = animation.translation(position, frame, place.translation);
    if let Some(tracks) = animation.joints.get(&position) {
        place.rotation = tracks.rotation.sample(frame, place.rotation);
        place.scale = tracks.scale.sample(frame, place.scale);
    }
    place
}

/// Goes from the places of the joints of a part to those of the whole model at a frame, `places` being its own.
fn placement_at(state: &EditState, part: usize, frame: f32, places: &[Affine3A]) -> Affine3A {
    let moment = PoseMoment {
        movement: state.played().map(|(movement, _)| (movement, frame)),
        held: &state.held,
    };
    let pose = ModelPose::new(&state.document, &moment);
    let there = pose.parts.get(part).and_then(|pose| pose.joints.first());
    let own = places.first();
    there
        .zip(own)
        .map_or(Affine3A::IDENTITY, |(there, own)| *there * own.inverse())
}

/// The selected joints of the part that the movement moves.
fn moved_joints(state: &EditState) -> Result<(usize, BTreeSet<usize>), EditFailure> {
    let (_, movement) = state.played().ok_or(OperationRefusal::NoMovement)?;
    let part = movement.owner.part();
    let mut parts: BTreeMap<usize, BTreeSet<usize>> = chosen_joints(state)?;
    let joints = parts.remove(&part).ok_or(OperationRefusal::NoMovement)?;
    Ok((part, joints))
}

/// The movement that is played, to change it.
pub(super) fn movement_mut(state: &mut EditState) -> Result<&mut PieceAnimation, OperationRefusal> {
    let movement = state.played().map(|(movement, _)| movement);
    let movement = movement.and_then(|movement| state.document.movements.get_mut(movement));
    Ok(&mut Arc::make_mut(movement.ok_or(OperationRefusal::NoMovement)?).animation)
}

#[cfg(test)]
mod tests {
    use std::f32::consts::FRAC_PI_2;

    use capsule_model::animation::ClipKey;
    use capsule_model::scene::{BodyMotion, LayerProperty, RootMotion};
    use glam::{Quat, Vec3};

    use super::*;
    use crate::document::testing::two_parts;
    use crate::movement::testing::{coloured, sliding};
    use crate::outline::{NodeSelection, OutlineNode};

    /// The second joint of the first part is selected, and goes along X.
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
            nodes: NodeSelection::only(OutlineNode::Joint { part: 0, joint: 1 }),
            movement: Some(0),
            ..EditState::default()
        }
    }

    fn place(state: &EditState, frame: f32) -> JointPlace {
        let animation = &state.document.movements[0].animation;
        place_at(animation, &state.document.parts[0].joints[1], 1, frame)
    }

    #[test]
    fn a_joint_that_is_moved_gets_keys_where_it_moves() {
        let mut state = state();
        let step = TransformStep {
            translation: Vec3::Z * 2.0,
            ..TransformStep::default()
        };
        pose_joints(&mut state, 5.0, &step).expect("a joint");
        assert_eq!(place(&state, 5.0).translation, Vec3::new(4.0, 1.0, 2.0));
        assert_eq!(state.keys.keys.len(), 3);
        let tracks = &state.document.movements[0].animation.joints[&1];
        assert_eq!(tracks.translation.axes[0].keys.len(), 3);
        assert!(tracks.rotation.axes[0].keys.is_empty());
    }

    #[test]
    fn a_body_that_is_smaller_than_its_movement_follows_the_mouse() {
        let mut state = state();
        Arc::make_mut(&mut state.document.movements[0]).motion.size = 0.5;
        let step = TransformStep {
            translation: Vec3::Z * 2.0,
            ..TransformStep::default()
        };
        pose_joints(&mut state, 5.0, &step).expect("a joint");
        assert_eq!(place(&state, 5.0).translation, Vec3::new(4.0, 1.0, 4.0));
    }

    #[test]
    fn a_root_that_stays_at_rest_moves_from_its_own_keys() {
        let mut state = state();
        Arc::make_mut(&mut state.document.movements[0]).motion.root = RootMotion::Still;
        state.nodes = NodeSelection::only(OutlineNode::Joint { part: 0, joint: 0 });
        let step = TransformStep {
            translation: Vec3::Z * 2.0,
            ..TransformStep::default()
        };
        for expected in [2.0, 4.0] {
            pose_joints(&mut state, 5.0, &step).expect("a joint");
            let animation = &state.document.movements[0].animation;
            let root = place_at(animation, &state.document.parts[0].joints[0], 0, 5.0);
            assert_eq!(root.translation.z, expected);
        }
    }

    #[test]
    fn a_joint_that_is_turned_stays_where_it_is() {
        let mut state = state();
        let step = TransformStep {
            pivot: Vec3::new(4.0, 1.0, 0.0),
            rotation: Quat::from_rotation_z(FRAC_PI_2),
            ..TransformStep::default()
        };
        pose_joints(&mut state, 5.0, &step).expect("a joint");
        let place = place(&state, 5.0);
        assert_eq!(place.translation, Vec3::new(4.0, 1.0, 0.0));
        assert!((place.rotation.z - FRAC_PI_2).abs() < 1e-5);
    }

    #[test]
    fn keys_keep_where_a_joint_is() {
        let mut state = state();
        let before = place(&state, 2.5);
        insert_keys(&mut state, 2.5, KeyKind::All).expect("a joint");
        assert_eq!((place(&state, 2.5), state.keys.keys.len()), (before, 9));
        edit_keys(&mut state, KeyEdit::Delete).expect("some keys");
        assert_eq!(place(&state, 2.5), before);
        assert_eq!(
            edit_keys(&mut state, KeyEdit::Delete),
            Err(OperationRefusal::NoKey.into())
        );
        state.movement = None;
        let refused = insert_keys(&mut state, 2.5, KeyKind::All);
        assert_eq!(refused, Err(OperationRefusal::NoMovement.into()));
    }

    /// The first surface is selected through its material, which the movement of its part colours.
    fn dressed() -> EditState {
        let mut state = state();
        let movement = Arc::make_mut(&mut state.document.movements[0]);
        movement.animation = coloured();
        let material = state.document.surfaces[0].material;
        Arc::make_mut(&mut state.document.movements[0])
            .animation
            .materials[0]
            .material = material;
        state.nodes = NodeSelection::only(OutlineNode::Material { surface: 0, material });
        state
    }

    fn colour_of(state: &EditState) -> KeyProperty {
        KeyProperty::Material {
            material: state.document.surfaces[0].material,
            property: MaterialProperty::Diffuse,
        }
    }

    #[test]
    fn a_colour_gets_its_three_numbers_at_a_moment() {
        let mut state = dressed();
        let colour = colour_of(&state);
        assert_eq!(numbers_at(&state, colour, 7.5), Some([1.0, 0.5, 0.5]));
        set_numbers(&mut state, colour, 5.0, [0.0, 0.0, 1.0]).expect("a material");
        assert_eq!(numbers_at(&state, colour, 5.0), Some([0.0, 0.0, 1.0]));
        assert_eq!(state.keys.keys.len(), 3);
        let animation = &state.document.movements[0].animation;
        let counts = animation.materials[0].diffuse.channels.axes.each_ref();
        assert_eq!(counts.map(|track| track.keys.len()), [3; 3]);
    }

    #[test]
    fn a_colour_with_a_single_moving_number_stays_the_same_elsewhere() {
        let mut state = dressed();
        let colour = colour_of(&state);
        let movement = Arc::make_mut(&mut state.document.movements[0]);
        for axis in [0, 2] {
            movement.animation.materials[0].diffuse.channels.axes[axis]
                .keys
                .clear();
        }
        let before = numbers_at(&state, colour, 10.0).expect("a colour");
        set_numbers(&mut state, colour, 5.0, [0.1, 0.2, 0.3]).expect("a material");
        assert_eq!(numbers_at(&state, colour, 5.0), Some([0.1, 0.2, 0.3]));
        assert_eq!(numbers_at(&state, colour, 10.0), Some(before));
    }

    #[test]
    fn keys_that_give_the_same_colour_change_together() {
        let mut state = dressed();
        let colour = colour_of(&state);
        for frame in [2.0, 3.0] {
            set_numbers(&mut state, colour, frame, [0.0, 0.5, 1.0]).expect("a material");
        }
        state.keys = state.keys_like(colour, [2.0, 5.0]);
        assert_eq!(state.keys.changes().len(), 2);
        assert_eq!(state.chosen_numbers(), Some((colour, [0.0, 0.5, 1.0])));
        set_keys(&mut state, [0.25; 3]).expect("chosen keys");
        assert_eq!(state.chosen_numbers(), Some((colour, [0.25; 3])));
        assert_eq!(numbers_at(&state, colour, 5.0), Some([1.0; 3]));
        // Keys that give other numbers have nothing in common.
        state.keys = KeySelection::of(&state.document.movements[0].animation, |_| true);
        assert_eq!(state.chosen_numbers(), None);
        state.keys = KeySelection::default();
        assert_eq!(state.chosen_numbers(), None);
        assert_eq!(
            set_keys(&mut state, [0.0; 3]),
            Err(OperationRefusal::NoKey.into())
        );
    }

    #[test]
    fn a_joint_only_changes_the_numbers_whose_keys_are_chosen() {
        let mut state = state();
        let joint = state.document.movements[0].animation.joints.keys().next();
        let place = KeyProperty::Joint {
            joint: *joint.expect("a joint that moves"),
            kind: ChannelKind::Position,
        };
        set_numbers(&mut state, place, 3.0, [7.0, 8.0, 9.0]).expect("a joint");
        state.keys.keys.retain(|key| key.track.axis == 1);
        assert_eq!(state.chosen_numbers(), Some((place, [7.0, 8.0, 9.0])));
        set_keys(&mut state, [1.0, 2.0, 3.0]).expect("chosen keys");
        assert_eq!(numbers_at(&state, place, 3.0), Some([7.0, 2.0, 9.0]));
        assert_eq!(state.keys.keys.len(), 1);
    }

    #[test]
    fn a_material_keeps_how_it_is() {
        let mut state = dressed();
        let material = state.document.surfaces[0].material;
        let own = Arc::make_mut(&mut state.document.materials[material]);
        own.material.layers = vec![capsule_model::material::TextureLayer::showing(0)];
        own.material.alpha = 0.25;
        insert_keys(&mut state, 2.5, KeyKind::All).expect("a material");
        assert_eq!(state.keys.keys.len(), 10);
        let transparency = KeyProperty::Material {
            material,
            property: MaterialProperty::Transparency,
        };
        assert_eq!(numbers_at(&state, transparency, 9.0), Some([0.75, 0.0, 0.0]));
        let position = MaterialProperty::Layer {
            layer: 0,
            property: LayerProperty::Position,
        };
        insert_keys(&mut state, 2.5, KeyKind::Material(position)).expect("a texture");
        assert_eq!(state.keys.keys.len(), 2);
        let missing = MaterialProperty::Layer {
            layer: 4,
            property: LayerProperty::Position,
        };
        assert_eq!(
            insert_keys(&mut state, 2.5, KeyKind::Material(missing)),
            Err(OperationRefusal::NothingSelected.into())
        );
        // The movements of a body are in a file that only knows its joints.
        let body = MovementOwner::Body(ClipKey { group: 0, index: 0 });
        Arc::make_mut(&mut state.document.movements[0]).owner = body;
        assert_eq!(
            insert_keys(&mut state, 2.5, KeyKind::All),
            Err(OperationRefusal::JointsOnly.into())
        );
    }
}
