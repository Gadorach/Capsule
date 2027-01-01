use std::ops::Range;

use glam::{Affine3A, Mat3A, Vec3A};

use crate::animation::AnimationClip;
use crate::motion::transform_between;

use super::{
    Attachment, BodyPose, ClipMoment, HeldPart, Joint, JointShift, JointSize, JointTransform, JointTurn,
    PartCopy, PoseLayer, Skeleton,
};

/// Slot of the joint that carries the whole body, whose height depends on the size of the body.
pub(super) const BODY_SLOT: usize = 1;

/// What to pose, and how.
#[derive(Debug, Clone, Copy)]
pub struct PoseRequest<'a> {
    /// Joints to pose.
    pub skeleton: &'a Skeleton,
    /// What the joints play: a joint follows the last layer that covers it, and stays at rest without any.
    pub layers: &'a [PoseLayer<'a>],
    /// Parts held by the body.
    pub attachments: &'a [Attachment],
    /// Turns added to the clips.
    pub turns: &'a [JointTurn],
    /// Sizes given besides the ones of the clips.
    pub sizes: &'a [JointSize],
    /// Movements added to the clips.
    pub shifts: &'a [JointShift],
    /// Whether the clips may move the root, or only the joints below it.
    pub moves_root: bool,
}

/// The transform of every joint at one moment, relative to the model.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Pose {
    joints: Vec<Affine3A>,
    slots: Vec<usize>,
    copies: Vec<PartCopy>,
}

impl Pose {
    /// Computes the pose.
    #[must_use]
    pub fn new(request: &PoseRequest) -> Self {
        Self::around(BodyPose::new(request), request)
    }

    /// The pose of a model whose body is already posed, what the body holds following it.
    #[must_use]
    pub fn around(body: BodyPose, request: &PoseRequest) -> Self {
        let skeleton = request.skeleton;
        let mut joints = body.into_joints();
        let posed = joints.len();
        for (index, joint) in skeleton.joints.iter().enumerate().skip(posed) {
            let held = held_part(joint, request.attachments).filter(|_| joint.parent.is_none());
            let held = held.and_then(|attachment| {
                let holder = joints.get(skeleton.joint_in(attachment.slot)?)?;
                Some(attachment.placement(holder))
            });
            joints.push(held.unwrap_or_else(|| {
                let local = local_transform(request, index, joint);
                joint.parent.map_or(local, |parent| joints[parent] * local)
            }));
        }
        let copies = request.attachments.iter();
        let copies = copies.filter(|attachment| attachment.copy > 0);
        Self {
            copies: copies
                .filter_map(|attachment| part_copy(request, attachment, &joints))
                .collect(),
            joints,
            slots: skeleton.slots.clone(),
        }
    }

    /// Transform of each joint.
    #[must_use]
    pub fn joints(&self) -> &[Affine3A] {
        &self.joints
    }

    /// The parts that the body holds once more.
    #[must_use]
    pub fn copies(&self) -> &[PartCopy] {
        &self.copies
    }

    /// Leaves out some of the parts that the body holds once more.
    pub fn remove_copies(&mut self, removed: &[HeldPart]) {
        self.copies.retain(|copy| !removed.contains(&copy.held()));
    }

    /// Transform of the joint in a slot.
    #[must_use]
    pub fn in_slot(&self, slot: usize) -> Option<Affine3A> {
        let joint = self.slots.iter().position(|&other| other == slot)?;
        self.joints.get(joint).copied()
    }

    /// Puts the joint in a slot elsewhere, without the ones below it.
    pub(super) fn place(&mut self, slot: usize, transform: Affine3A) {
        let joint = self.slots.iter().position(|&other| other == slot);
        if let Some(joint) = joint.and_then(|joint| self.joints.get_mut(joint)) {
            *joint = transform;
        }
    }

    /// Puts a part that the body holds elsewhere, with all its joints.
    pub fn place_part(&mut self, skeleton: &Skeleton, held: HeldPart, transform: Affine3A) {
        let joints = self.joints_of_mut(skeleton, held);
        let Some(first) = joints.first() else {
            return;
        };
        let movement = transform * first.inverse();
        for joint in joints {
            *joint = movement * *joint;
        }
    }

    /// Turns a part to the camera around its place, its top staying as high as it can on the screen.
    ///
    /// `view` goes from where the pose is to the camera.
    pub fn face_camera(&mut self, skeleton: &Skeleton, held: HeldPart, view: &Affine3A) {
        let joints = self.joints_of_mut(skeleton, held);
        let Some(first) = joints.first() else {
            return;
        };
        let turn = turned_to_camera(first, view) * first.inverse();
        for joint in joints {
            *joint = turn * *joint;
        }
    }

    /// Leaves a part between where it was in an earlier pose and where its joint holds it, `share` being the one of its
    /// earlier place.
    ///
    /// Each axis goes straight from one to the other, so that a part that turns fast shrinks on its way.
    pub fn delay(&mut self, skeleton: &Skeleton, held: HeldPart, before: &Self, share: f32) {
        let before = before.joints_of(skeleton, held);
        for (joint, before) in self.joints_of_mut(skeleton, held).iter_mut().zip(before) {
            let mixed = |from: Vec3A, to: Vec3A| to.lerp(from, share);
            *joint = Affine3A {
                matrix3: Mat3A::from_cols(
                    mixed(before.matrix3.x_axis, joint.matrix3.x_axis),
                    mixed(before.matrix3.y_axis, joint.matrix3.y_axis),
                    mixed(before.matrix3.z_axis, joint.matrix3.z_axis),
                ),
                translation: mixed(before.translation, joint.translation),
            };
        }
    }

    /// The transforms of the joints of a part, none when the body does not hold it.
    fn joints_of(&self, skeleton: &Skeleton, held: HeldPart) -> &[Affine3A] {
        let joints = if held.copy == 0 {
            self.joints.get(joints_of_part(skeleton, held.part))
        } else {
            let mut copies = self.copies.iter();
            let copy = copies.find(|copy| copy.held() == held);
            copy.map(|copy| copy.joints.as_slice())
        };
        joints.unwrap_or_default()
    }

    fn joints_of_mut(&mut self, skeleton: &Skeleton, held: HeldPart) -> &mut [Affine3A] {
        let joints = if held.copy == 0 {
            self.joints.get_mut(joints_of_part(skeleton, held.part))
        } else {
            let mut copies = self.copies.iter_mut();
            let copy = copies.find(|copy| copy.held() == held);
            copy.map(|copy| copy.joints.as_mut_slice())
        };
        joints.unwrap_or_default()
    }

    /// The pose once the model is placed in the world.
    #[must_use]
    pub fn placed(mut self, placement: Affine3A) -> Self {
        let copies = self.copies.iter_mut().flat_map(|copy| &mut copy.joints);
        for joint in self.joints.iter_mut().chain(copies) {
            *joint = placement * *joint;
        }
        self
    }

    /// The pose between this one and a close one, `share` going from 0 to 1.
    #[must_use]
    pub fn towards(&self, next: &Self, share: f32) -> Self {
        let between = |from: &[Affine3A], to: &[Affine3A]| -> Vec<Affine3A> {
            let joints = from.iter().zip(to);
            joints
                .map(|(from, to)| transform_between(from, to, share))
                .collect()
        };
        let copies = next.copies.iter().map(|next| {
            let mut copies = self.copies.iter();
            let before = copies.find(|copy| copy.held() == next.held());
            before.map_or_else(
                || next.clone(),
                |before| PartCopy {
                    joints: between(&before.joints, &next.joints),
                    ..next.clone()
                },
            )
        });
        Self {
            joints: between(&self.joints, &next.joints),
            slots: self.slots.clone(),
            copies: copies.collect(),
        }
    }
}

/// Positions of the joints of a part in the model.
fn joints_of_part(skeleton: &Skeleton, part: usize) -> Range<usize> {
    let of_part = |joint: &Joint| joint.part == part;
    let first = skeleton.joints.iter().position(of_part).unwrap_or_default();
    let count = skeleton.joints.iter().filter(|joint| of_part(joint)).count();
    first..first + count
}

/// The joint in its place, its Z axis going to the camera.
fn turned_to_camera(joint: &Affine3A, view: &Affine3A) -> Affine3A {
    let camera = view.inverse();
    let ahead = (camera.translation - joint.translation).normalize_or(Vec3A::Z);
    let side = camera.matrix3.y_axis.cross(ahead).normalize_or(Vec3A::X);
    let axes = joint.matrix3;
    Affine3A {
        matrix3: Mat3A::from_cols(
            side * axes.x_axis.length(),
            ahead.cross(side) * axes.y_axis.length(),
            ahead * axes.z_axis.length(),
        ),
        translation: joint.translation,
    }
}

/// A part held by one more joint, `body` being the transforms of the joints of the model.
fn part_copy(request: &PoseRequest, attachment: &Attachment, body: &[Affine3A]) -> Option<PartCopy> {
    let skeleton = request.skeleton;
    let holder = body.get(skeleton.joint_in(attachment.slot)?)?;
    let is_own = |joint: &Joint| joint.part == attachment.part;
    let first_joint = skeleton.joints.iter().position(is_own)?;
    let own = skeleton.joints.iter().enumerate().skip(first_joint);
    let mut joints: Vec<Affine3A> = Vec::new();
    for (index, joint) in own.take_while(|(_, joint)| is_own(joint)) {
        let parent = joint.parent.and_then(|parent| parent.checked_sub(first_joint));
        let parent = parent.and_then(|parent| joints.get(parent));
        joints.push(parent.map_or_else(
            || attachment.placement(holder),
            |parent| *parent * local_transform(request, index, joint),
        ));
    }
    Some(PartCopy {
        part: attachment.part,
        copy: attachment.copy,
        first_joint,
        joints,
    })
}

fn held_part<'a>(joint: &Joint, attachments: &'a [Attachment]) -> Option<&'a Attachment> {
    attachments
        .iter()
        .find(|attachment| attachment.part == joint.part && attachment.copy == 0)
}

/// The transform of a joint from the one it follows, as the clips and what is added to them put it.
pub(super) fn local_transform(request: &PoseRequest, index: usize, joint: &Joint) -> Affine3A {
    let skeleton = request.skeleton;
    let slot = skeleton.slots.get(index).copied();
    let on_side = |slot: Option<usize>, joint: &Joint, clip: &AnimationClip, moment: &ClipMoment| {
        let rest = JointTransform::from(joint);
        let tracks = slot.and_then(|slot| clip.tracks.get(&slot));
        let Some(tracks) = tracks.filter(|_| index != 0 || request.moves_root) else {
            return rest;
        };
        let frame = moment.frame;
        let scale = if slot == Some(BODY_SLOT) {
            moment.scale
        } else {
            1.0
        };
        JointTransform {
            translation: tracks.translation.sample(frame, rest.translation) * scale,
            rotation: Joint::rotation(tracks.rotation.sample(frame, joint.rotation)),
            scale: tracks.scale.sample(frame, rest.scale),
        }
    };
    let in_clip = |clip: &AnimationClip, moment: &ClipMoment| {
        let partner = moment
            .mirrored_joints
            .and_then(|joints| joints.get(slot?))
            .copied();
        let partner = partner.and_then(|slot| Some((slot, &skeleton.joints[skeleton.joint_in(slot)?])));
        match partner {
            Some((slot, joint)) => on_side(Some(slot), joint, clip, moment).mirrored(),
            None => on_side(slot, joint, clip, moment),
        }
    };
    let at = |moment: Option<ClipMoment>| {
        let Some(moment) = moment else {
            return JointTransform::from(joint);
        };
        let transform = in_clip(moment.clip, &moment);
        moment.mixed.map_or(transform, |(other, share)| {
            transform.mixed(&in_clip(other, &moment), share)
        })
    };
    let mixed = |transform: JointTransform, left: Option<(JointTransform, f32)>| {
        left.map_or(transform, |(left, share)| transform.mixed(&left, share))
    };
    let layer = request.layers.iter().rev().find(|layer| layer.covers(slot));
    let transform = at(layer.and_then(|layer| layer.moment));
    // What remains of the first pose shows through all the others.
    let leaving = layer.into_iter().flat_map(|layer| layer.leaving.iter().rev());
    let left = leaving.fold(None, |before, &(moment, share)| {
        Some((mixed(at(Some(moment)), before), share))
    });
    let mut transform = mixed(transform, left);
    let turns = || request.turns.iter().filter(|turn| Some(turn.slot) == slot);
    for turn in turns().filter(|turn| !turn.is_around_holder) {
        transform.rotation = super::compose(transform.rotation, turn.rotation);
    }
    for given in request.sizes.iter().filter(|given| Some(given.slot) == slot) {
        transform.scale *= given.size;
    }
    for shift in request.shifts.iter().filter(|shift| Some(shift.slot) == slot) {
        transform.translation += shift.movement;
    }
    turns()
        .filter(|turn| turn.is_around_holder)
        .fold(transform.matrix(), |matrix, turn| {
            Affine3A::from_quat(turn.rotation) * matrix
        })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::f32::consts::PI;

    use glam::{Quat, Vec3};

    use super::*;
    use crate::animation::{Interpolation, JointTracks, Keyframe, Track, VectorTrack};

    fn clip(height: f32) -> AnimationClip {
        let still = |value| Track {
            keys: vec![Keyframe {
                frame: 0.0,
                value,
                arriving: 0.0,
                leaving: 0.0,
                interpolation: Interpolation::Hold,
            }],
        };
        let tracks = JointTracks {
            translation: VectorTrack {
                axes: [Track::default(), still(height), Track::default()],
            },
            ..JointTracks::default()
        };
        AnimationClip {
            length: 1.0,
            tracks: BTreeMap::from([(0, tracks)]),
        }
    }

    fn skeleton() -> Skeleton {
        let joint = |parent, translation| Joint {
            parent,
            part: 0,
            translation,
            rotation: Vec3::ZERO,
            scale: Vec3::ONE,
            inverse_bind: Affine3A::IDENTITY,
        };
        Skeleton {
            joints: vec![joint(None, Vec3::ZERO), joint(Some(0), Vec3::X)],
            slots: vec![0, 1],
        }
    }

    fn end(layers: &[PoseLayer]) -> Vec3 {
        turned_end(layers, &[])
    }

    fn turned_end(layers: &[PoseLayer], turns: &[JointTurn]) -> Vec3 {
        let skeleton = skeleton();
        let pose = Pose::new(&PoseRequest {
            skeleton: &skeleton,
            layers,
            attachments: &[],
            turns,
            sizes: &[],
            shifts: &[],
            moves_root: true,
        });
        pose.joints()[1].translation.into()
    }

    fn layer(clip: &AnimationClip) -> PoseLayer<'_> {
        PoseLayer {
            moment: Some(ClipMoment {
                clip,
                frame: 0.0,
                scale: 1.0,
                mirrored_joints: None,
                mixed: None,
            }),
            leaving: Vec::new(),
            slots: None,
        }
    }

    #[test]
    fn a_child_follows_its_parent() {
        assert_eq!(end(&[]), Vec3::X);
        assert_eq!(end(&[layer(&clip(8.0))]), Vec3::new(1.0, 8.0, 0.0));
    }

    #[test]
    fn a_part_that_faces_the_camera_keeps_its_place_and_its_size() {
        let mut skeleton = skeleton();
        skeleton.joints.push(Joint {
            parent: None,
            part: 1,
            ..skeleton.joints[1].clone()
        });
        let place = Attachment::in_degrees(1, 1, Vec3::Y, Vec3::new(0.0, 30.0, 0.0));
        let mut attachments = [place, place].map(|place| Attachment {
            size: Vec3::splat(2.0),
            ..place
        });
        Attachment::number(&mut attachments);
        let mut pose = Pose::new(&PoseRequest {
            skeleton: &skeleton,
            layers: &[],
            attachments: &attachments,
            turns: &[],
            sizes: &[],
            shifts: &[],
            moves_root: true,
        });
        let before = pose.clone();
        let eye = Vec3::new(1.0, 1.0, -50.0);
        let camera = Affine3A::from_scale_rotation_translation(Vec3::ONE, Quat::from_rotation_y(PI), eye);
        for attachment in &attachments {
            pose.face_camera(&skeleton, attachment.held(), &camera.inverse());
        }
        assert_eq!(pose.joints()[..2], before.joints()[..2]);
        for joint in [pose.joints()[2], pose.copies()[0].joints[0]] {
            assert!(
                joint
                    .translation
                    .abs_diff_eq(before.joints()[2].translation, 1e-4)
            );
            assert!(joint.matrix3.z_axis.abs_diff_eq(Vec3A::NEG_Z * 2.0, 1e-4));
            assert!(joint.matrix3.y_axis.abs_diff_eq(Vec3A::Y * 2.0, 1e-4));
        }
    }

    #[test]
    fn a_part_is_held_by_the_joint_in_its_slot() {
        let mut skeleton = skeleton();
        let hand = Joint {
            parent: None,
            part: 1,
            ..skeleton.joints[1].clone()
        };
        skeleton.joints.insert(1, skeleton.joints[1].clone());
        skeleton.joints[1].translation = Vec3::Z;
        skeleton.joints.push(hand);
        skeleton.slots = vec![0, 9, 1];
        let pose = Pose::new(&PoseRequest {
            skeleton: &skeleton,
            layers: &[],
            attachments: &[Attachment::in_degrees(1, 1, Vec3::Y, Vec3::ZERO)],
            turns: &[],
            sizes: &[],
            shifts: &[],
            moves_root: true,
        });
        assert_eq!(pose.joints()[3].translation, Vec3::new(1.0, 1.0, 0.0).into());
        assert_eq!(pose.in_slot(1), Some(pose.joints()[2]));
        assert_eq!(pose.in_slot(2), None);
    }

    #[test]
    fn the_same_part_can_be_held_by_two_joints() {
        let mut skeleton = skeleton();
        let hand = Joint {
            parent: None,
            part: 1,
            translation: Vec3::ZERO,
            ..skeleton.joints[1].clone()
        };
        let finger = Joint {
            parent: Some(2),
            translation: Vec3::Z,
            ..hand.clone()
        };
        skeleton.joints.extend([hand, finger]);
        let mut held = [
            Attachment::in_degrees(1, 1, Vec3::Y, Vec3::ZERO),
            Attachment::in_degrees(1, 0, Vec3::Y, Vec3::ZERO),
        ];
        Attachment::number(&mut held);
        let pose = |attachments: &[Attachment]| {
            Pose::new(&PoseRequest {
                skeleton: &skeleton,
                layers: &[],
                attachments,
                turns: &[],
                sizes: &[],
                shifts: &[],
                moves_root: true,
            })
        };
        let whole = pose(&held);
        assert_eq!(whole.joints()[3].translation, Vec3::ONE.into());
        let [copy] = whole.copies() else {
            panic!("one copy");
        };
        let places = copy.joints.iter().map(|joint| Vec3::from(joint.translation));
        assert_eq!(copy.first_joint, 2);
        assert!(places.eq([Vec3::Y, Vec3::new(0.0, 1.0, 1.0)]));
        // It goes on by itself while the first one is away.
        assert_eq!(pose(&held[1..]).copies(), whole.copies());
        let mut away = whole.clone();
        away.place_part(
            &skeleton,
            held[0].held(),
            Affine3A::from_translation(Vec3::X * 5.0),
        );
        assert_eq!(away.joints()[3].translation, Vec3::new(5.0, 0.0, 1.0).into());
        assert_eq!(away.copies(), whole.copies());
        away.place_part(
            &skeleton,
            held[1].held(),
            Affine3A::from_translation(Vec3::X * 7.0),
        );
        assert_eq!(
            away.copies()[0].joints[1].translation,
            Vec3::new(7.0, 0.0, 1.0).into()
        );
        let moved = whole.clone().placed(Affine3A::from_translation(Vec3::X * 2.0));
        let middle = whole.towards(&moved, 0.5);
        assert_eq!(
            middle.copies()[0].joints[0].translation,
            Vec3::new(1.0, 1.0, 0.0).into()
        );
        let mut late = moved.clone();
        late.delay(&skeleton, HeldPart { part: 1, copy: 1 }, &whole, 0.75);
        assert_eq!(late.joints(), moved.joints());
        assert_eq!(
            late.copies()[0].joints[0].translation,
            Vec3::new(0.5, 1.0, 0.0).into()
        );
        late.delay(&skeleton, HeldPart { part: 1, copy: 0 }, &whole, 0.5);
        assert_eq!(late.joints()[..2], moved.joints()[..2]);
        assert_eq!(late.joints()[2..], middle.joints()[2..]);
        late.remove_copies(&[held[0].held()]);
        assert_eq!(late.copies().len(), 1);
        late.remove_copies(&[held[1].held()]);
        assert!(late.copies().is_empty());
    }

    #[test]
    fn a_pose_can_be_between_two_moments() {
        let (low, high) = (clip(0.0), clip(8.0));
        let leaving = ClipMoment {
            clip: &low,
            frame: 0.0,
            scale: 1.0,
            mirrored_joints: None,
            mixed: None,
        };
        let layer = PoseLayer {
            leaving: vec![(leaving, 0.25)],
            ..layer(&high)
        };
        assert_eq!(end(std::slice::from_ref(&layer)), Vec3::new(1.0, 6.0, 0.0));
        let before = ClipMoment {
            clip: &high,
            ..leaving
        };
        let layer = PoseLayer {
            leaving: vec![(leaving, 0.25), (before, 0.5)],
            ..layer
        };
        assert_eq!(end(&[layer]), Vec3::new(1.0, 7.0, 0.0));
    }

    #[test]
    fn a_mirrored_clip_swaps_left_and_right() {
        let mut skeleton = skeleton();
        skeleton.joints[1].translation = Vec3::new(2.0, 0.0, 1.0);
        skeleton.joints.push(Joint {
            translation: Vec3::new(-2.0, 0.0, 1.0),
            ..skeleton.joints[1].clone()
        });
        skeleton.slots.push(2);
        let raised = AnimationClip {
            tracks: BTreeMap::from([(1, clip(8.0).tracks[&0].clone())]),
            ..clip(8.0)
        };
        let moment = ClipMoment {
            clip: &raised,
            frame: 0.0,
            scale: 1.0,
            mirrored_joints: Some(&[0, 2, 1]),
            mixed: None,
        };
        let pose = Pose::new(&PoseRequest {
            skeleton: &skeleton,
            layers: &[PoseLayer {
                moment: Some(moment),
                ..layer(&raised)
            }],
            attachments: &[],
            turns: &[],
            sizes: &[],
            shifts: &[],
            moves_root: true,
        });
        let places: Vec<Vec3> = pose
            .joints()
            .iter()
            .map(|joint| joint.translation.into())
            .collect();
        assert_eq!(
            places,
            [Vec3::ZERO, Vec3::new(2.0, 0.0, 1.0), Vec3::new(-2.0, 8.0, 1.0)]
        );
    }

    #[test]
    fn a_joint_beyond_the_list_is_the_same_on_both_sides() {
        let raised = clip(8.0);
        let moment = |mirrored_joints| ClipMoment {
            clip: &raised,
            frame: 0.0,
            scale: 1.0,
            mirrored_joints,
            mixed: None,
        };
        let place = |mirrored_joints| {
            end(&[PoseLayer {
                moment: Some(moment(mirrored_joints)),
                ..layer(&raised)
            }])
        };
        assert_eq!(place(Some(&[0])), place(None));
    }

    #[test]
    fn a_layer_only_moves_its_joints() {
        let (low, high) = (clip(2.0), clip(8.0));
        let above = |slots| PoseLayer {
            slots: Some(slots),
            ..layer(&high)
        };
        assert_eq!(end(&[layer(&low), above(&[1])]).y, 2.0);
        assert_eq!(end(&[layer(&low), above(&[0])]).y, 8.0);
    }

    #[test]
    fn a_turned_joint_turns_its_children() {
        let turn = JointTurn {
            slot: 0,
            rotation: Quat::from_rotation_y(std::f32::consts::PI),
            is_around_holder: false,
        };
        assert!(turned_end(&[], &[turn]).abs_diff_eq(Vec3::NEG_X, 1e-5));
    }

    #[test]
    fn what_a_shorter_joint_holds_is_nearer() {
        let skeleton = skeleton();
        let pose = Pose::new(&PoseRequest {
            skeleton: &skeleton,
            layers: &[],
            attachments: &[],
            turns: &[],
            sizes: &[JointSize {
                slot: 0,
                size: Vec3::new(0.25, 1.0, 1.0),
            }],
            shifts: &[],
            moves_root: true,
        });
        assert_eq!(pose.joints()[1].translation, (Vec3::X * 0.25).into());
    }

    #[test]
    fn a_joint_moves_with_all_it_holds() {
        let skeleton = skeleton();
        let pose = Pose::new(&PoseRequest {
            skeleton: &skeleton,
            layers: &[],
            attachments: &[],
            turns: &[],
            sizes: &[],
            shifts: &[JointShift {
                slot: 0,
                movement: Vec3::Y * 20.0,
            }],
            moves_root: true,
        });
        assert_eq!(pose.joints()[1].translation, Vec3::new(1.0, 20.0, 0.0).into());
    }

    #[test]
    fn a_joint_can_turn_around_the_one_that_holds_it() {
        let turn = |is_around_holder| JointTurn {
            slot: 1,
            rotation: Quat::from_rotation_y(std::f32::consts::PI),
            is_around_holder,
        };
        assert!(turned_end(&[], &[turn(false)]).abs_diff_eq(Vec3::X, 1e-5));
        assert!(turned_end(&[], &[turn(true)]).abs_diff_eq(Vec3::NEG_X, 1e-5));
    }

    #[test]
    fn two_clips_can_share_a_pose() {
        let (low, high) = (clip(0.0), clip(8.0));
        let moment = ClipMoment {
            clip: &low,
            frame: 0.0,
            scale: 1.0,
            mirrored_joints: None,
            mixed: Some((&high, 0.5)),
        };
        let layer = PoseLayer {
            moment: Some(moment),
            ..layer(&low)
        };
        assert_eq!(end(&[layer]), Vec3::new(1.0, 4.0, 0.0));
    }

    #[test]
    fn half_way_between_two_poses_is_in_the_middle() {
        let pose = |place| Pose {
            joints: vec![Affine3A::from_translation(place)],
            slots: vec![0],
            copies: Vec::new(),
        };
        let middle = pose(Vec3::ZERO).towards(&pose(Vec3::X * 4.0), 0.5);
        assert_eq!(middle, pose(Vec3::X * 2.0));
    }
}
