use glam::{Affine3A, Vec3};

use super::pose::BODY_SLOT;
use super::{ClipMoment, Joint, SkinnedJoint};
use crate::animation::{AnimationClip, Interpolation, JointTracks, Keyframe, Track, VectorTrack};

/// The joints of a model.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Skeleton {
    /// Joints of every part, parents before children.
    pub joints: Vec<Joint>,
    /// For each joint of the body, its number in the skeleton every borg shares, which everything but the model uses.
    pub slots: Vec<usize>,
}

impl Skeleton {
    /// The joint of the model in a slot.
    #[must_use]
    pub fn joint_in(&self, slot: usize) -> Option<usize> {
        self.slots.iter().position(|&other| other == slot)
    }

    /// A clip that holds every joint of the body where a moment of another clip puts it, for any skeleton to show.
    #[must_use]
    pub fn still(&self, moment: &ClipMoment<'_>) -> AnimationClip {
        let joints = self.slots.iter().zip(&self.joints);
        let tracks = joints.map(|(&slot, joint)| {
            let tracks = moment.clip.tracks.get(&slot);
            let sample = |track: fn(&JointTracks) -> &VectorTrack, rest: Vec3| {
                tracks.map_or(rest, |tracks| track(tracks).sample(moment.frame, rest))
            };
            let size = if slot == BODY_SLOT { moment.scale } else { 1.0 };
            let tracks = JointTracks {
                translation: held(sample(|tracks| &tracks.translation, joint.translation) * size),
                rotation: held(sample(|tracks| &tracks.rotation, joint.rotation)),
                scale: held(sample(|tracks| &tracks.scale, joint.scale)),
            };
            (slot, tracks)
        });
        AnimationClip {
            length: 0.0,
            tracks: tracks.collect(),
        }
    }

    /// What the joints of the model do to its vertices in a pose, given the transforms of the joints.
    pub fn skin(&self, pose: &[Affine3A]) -> impl Iterator<Item = SkinnedJoint> {
        self.skin_from(0, pose)
    }

    /// The same for the joints that follow one of them.
    pub fn skin_from(&self, first_joint: usize, pose: &[Affine3A]) -> impl Iterator<Item = SkinnedJoint> {
        pose.iter()
            .zip(self.joints.iter().skip(first_joint))
            .map(|(transform, joint)| SkinnedJoint {
                skin: *transform * joint.inverse_bind,
                ..SkinnedJoint::from(*transform)
            })
    }
}

/// Tracks that never change.
fn held(value: Vec3) -> VectorTrack {
    VectorTrack {
        axes: value.to_array().map(|value| Track {
            keys: vec![Keyframe {
                frame: 0.0,
                value,
                arriving: 0.0,
                leaving: 0.0,
                interpolation: Interpolation::Hold,
            }],
        }),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    #[test]
    fn a_still_clip_holds_the_joints_a_clip_moves_and_those_it_leaves_at_rest() {
        let rest = Vec3::new(1.0, 2.0, 3.0);
        let joint = Joint {
            parent: None,
            part: 0,
            translation: rest,
            rotation: Vec3::splat(TURN),
            scale: Vec3::ONE,
            inverse_bind: Affine3A::IDENTITY,
        };
        let skeleton = Skeleton {
            joints: vec![joint.clone(), joint],
            slots: vec![BODY_SLOT, BODY_SLOT + 1],
        };
        let raised = JointTracks {
            translation: held(Vec3::Y * 40.0),
            ..JointTracks::default()
        };
        let clip = AnimationClip {
            length: 9.0,
            tracks: BTreeMap::from([(BODY_SLOT, raised)]),
        };
        let still = skeleton.still(&ClipMoment {
            clip: &clip,
            frame: 4.0,
            scale: 0.5,
            mirrored_joints: None,
            mixed: None,
        });
        let place = |slot: usize| still.tracks[&slot].translation.sample(0.0, Vec3::ZERO);
        assert_eq!((place(BODY_SLOT), place(BODY_SLOT + 1)), (Vec3::Y * 20.0, rest));
        let turn = still.tracks[&BODY_SLOT].rotation.sample(0.0, Vec3::ZERO);
        assert_eq!(turn, Vec3::splat(TURN));
    }

    /// Turns whose rounded transforms do not give the same place back.
    const TURNS: usize = 50;
    const TURN: f32 = 0.013;

    #[test]
    fn a_joint_that_turns_on_itself_keeps_the_very_same_place() {
        let place = Vec3::new(-350.0, 0.0, -700.0);
        let skeleton = Skeleton {
            joints: vec![Joint {
                parent: None,
                part: 0,
                translation: place,
                rotation: Vec3::ZERO,
                scale: Vec3::ONE,
                inverse_bind: Affine3A::from_translation(-place),
            }],
            slots: Vec::new(),
        };
        for turn in 0..TURNS {
            let pose = Joint::transform(place, Vec3::splat(TURN) * turn as f32, Vec3::ONE);
            let joint = skeleton.skin(&[pose]).next().expect("the joint");
            assert_eq!(joint.place, place);
            assert!(joint.skin.transform_point3(place).abs_diff_eq(place, 1e-2));
        }
    }
}
