use std::sync::Arc;

use glam::{Affine3A, Vec3};

use super::body_motion::ROOT;
use super::facing::turned_to_camera;
use super::{PieceAnimation, PieceMoment, PiecePose, RootMotion};
use crate::animation::ChannelKind;
use crate::skeleton::{Joint, Skeleton};

/// One of the models of a scene, with its movements.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ScenePiece {
    /// Position of its first joint in the model that holds every piece.
    pub first_joint: usize,
    /// Its joints, their parents being given by their position in the piece.
    pub skeleton: Arc<Skeleton>,
    /// Joints that show nothing unless a movement shows them, by position in the piece.
    pub hidden_joints: Vec<usize>,
    /// Joints that always face the camera, by position in the piece.
    pub facing_joints: Vec<usize>,
    /// Its movements.
    pub animations: Vec<PieceAnimation>,
}

impl ScenePiece {
    /// A part of a model as a piece without movements, `joints` being those of the whole model.
    pub(crate) fn of_part(joints: &[Joint], part: usize) -> Self {
        let first_joint = joints.iter().take_while(|joint| joint.part < part).count();
        let own = joints.iter().filter(|joint| joint.part == part);
        let joints: Vec<_> = own
            .map(|joint| Joint {
                parent: joint.parent.map(|parent| parent - first_joint),
                part: 0,
                ..joint.clone()
            })
            .collect();
        Self {
            first_joint,
            skeleton: Arc::new(Skeleton {
                slots: (0..joints.len()).collect(),
                joints,
            }),
            ..Self::default()
        }
    }

    /// Where its first joint is before anything moves it.
    #[must_use]
    pub fn place(&self) -> Affine3A {
        let pose = self.pose(&PieceMoment::default());
        pose.joints.first().copied().unwrap_or_default()
    }

    /// Computes the transforms of the joints at one moment.
    #[must_use]
    pub fn pose(&self, moment: &PieceMoment) -> PiecePose {
        let count = self.skeleton.joints.len();
        let mut pose = PiecePose {
            joints: Vec::with_capacity(count),
            visible: Vec::with_capacity(count),
        };
        let mut branches: Vec<Option<bool>> = Vec::with_capacity(count);
        for (index, joint) in self.skeleton.joints.iter().enumerate() {
            let is_root = joint.parent.is_none();
            let (mut translation, mut rotation, mut scale) = (joint.translation, joint.rotation, joint.scale);
            let (mut shows_joint, mut shows_branch) = (None, None);
            if let Some((animation, frame)) = moment.animation {
                let root = if index == ROOT {
                    moment.motion.root
                } else {
                    RootMotion::Whole
                };
                let reach = moment.motion.reach_in(animation, index);
                let there = |frame| animation.translation(index, frame, joint.translation) * reach;
                translation = match root {
                    RootMotion::Whole => there(frame),
                    RootMotion::Travel => translation + there(frame) - there(0.0),
                    RootMotion::Still => translation,
                };
                if let Some(tracks) = animation.joints.get(&index) {
                    if root.plays(ChannelKind::Rotation) {
                        rotation = tracks.rotation.sample(frame, rotation);
                    }
                    if root.plays(ChannelKind::Size) {
                        scale = tracks.scale.sample(frame, scale);
                    }
                }
                if let Some(tracks) = animation.visibility.get(&index) {
                    shows_joint = tracks.shows_joint(frame);
                    shows_branch = tracks.shows_branch(frame);
                }
            }
            if is_root {
                translation = moment.translation.unwrap_or(translation);
                rotation = moment.rotation.unwrap_or(rotation);
                scale = moment.scale.unwrap_or(scale) * moment.zoom.unwrap_or(1.0);
            }
            let mut local = Joint::transform(translation, rotation, scale);
            if is_root {
                local *= Joint::transform(Vec3::ZERO, moment.spin, Vec3::ONE);
            }
            pose.joints
                .push(joint.parent.map_or(local, |parent| pose.joints[parent] * local));
            let branch = shows_branch.or_else(|| joint.parent.and_then(|parent| branches[parent]));
            branches.push(branch);
            let is_shown = shows_joint
                .or(branch)
                .unwrap_or_else(|| !self.hidden_joints.contains(&index));
            pose.visible.push(is_shown);
        }
        pose
    }

    /// Turns to the camera the joints that always face it, `view` going from the scene to the camera.
    pub fn face_camera(&self, pose: &mut PiecePose, view: &Affine3A) {
        for &joint in &self.facing_joints {
            if let Some(transform) = pose.joints.get_mut(joint) {
                *transform = turned_to_camera(transform, view);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::f32::consts::FRAC_PI_2;

    use super::*;
    use crate::animation::{Interpolation, JointTracks, Keyframe, Track, VectorTrack};
    use crate::scene::{BodyMotion, VisibilityTracks};

    fn piece() -> ScenePiece {
        let joint = |parent| Joint {
            parent,
            part: 0,
            translation: Vec3::X,
            rotation: Vec3::ZERO,
            scale: Vec3::ONE,
            inverse_bind: Affine3A::IDENTITY,
        };
        ScenePiece {
            skeleton: Arc::new(Skeleton {
                joints: vec![joint(None), joint(Some(0)), joint(Some(1))],
                slots: vec![0, 1, 2],
            }),
            hidden_joints: vec![1],
            ..ScenePiece::default()
        }
    }

    fn still(value: f32) -> Track {
        Track {
            keys: vec![Keyframe {
                frame: 0.0,
                value,
                arriving: 0.0,
                leaving: 0.0,
                interpolation: Interpolation::Hold,
            }],
        }
    }

    #[test]
    fn a_place_given_to_the_piece_moves_everything() {
        let pose = piece().pose(&PieceMoment {
            translation: Some(Vec3::Y),
            ..PieceMoment::default()
        });
        assert_eq!(pose.joints[2].translation, Vec3::new(2.0, 1.0, 0.0).into());
        assert_eq!(pose.visible, [true, false, true]);
    }

    #[test]
    fn a_root_goes_no_further_than_it_may() {
        let key = |frame, value| Keyframe {
            frame,
            value,
            arriving: 0.0,
            leaving: 0.0,
            interpolation: Interpolation::Linear,
        };
        let along = |keys| VectorTrack {
            axes: [Track::default(), Track::default(), Track { keys }],
        };
        let tracks = JointTracks {
            translation: along(vec![key(0.0, 5.0), key(10.0, 25.0)]),
            rotation: along(vec![key(0.0, FRAC_PI_2)]),
            ..JointTracks::default()
        };
        let animation = PieceAnimation {
            joints: BTreeMap::from([(0, tracks)]),
            ..PieceAnimation::default()
        };
        let place = |root| {
            let pose = piece().pose(&PieceMoment {
                animation: Some((&animation, 5.0)),
                motion: BodyMotion {
                    root,
                    ..BodyMotion::default()
                },
                ..PieceMoment::default()
            });
            [0, 1].map(|joint| Vec3::from(pose.joints[joint].translation))
        };
        assert_eq!(place(RootMotion::Still), [Vec3::X, Vec3::X * 2.0]);
        let travelled = Vec3::new(1.0, 0.0, 10.0);
        assert_eq!(place(RootMotion::Travel), [travelled, travelled + Vec3::X]);
        let moved = Vec3::new(1.0, 0.0, 15.0);
        let [root, next] = place(RootMotion::Whole);
        assert_eq!(root, moved);
        assert!(next.abs_diff_eq(moved + Vec3::Y, 1e-6));
    }

    #[test]
    fn a_larger_body_is_carried_higher() {
        let tracks = JointTracks {
            translation: VectorTrack {
                axes: [Track::default(), still(3.0), Track::default()],
            },
            ..JointTracks::default()
        };
        let animation = PieceAnimation {
            joints: BTreeMap::from([(1, tracks.clone()), (2, tracks)]),
            ..PieceAnimation::default()
        };
        let pose = piece().pose(&PieceMoment {
            animation: Some((&animation, 0.0)),
            motion: BodyMotion {
                size: 2.0,
                ..BodyMotion::default()
            },
            ..PieceMoment::default()
        });
        assert_eq!(pose.joints[1].translation, Vec3::new(3.0, 6.0, 0.0).into());
        assert_eq!(pose.joints[2].translation, Vec3::new(4.0, 9.0, 0.0).into());
    }

    #[test]
    fn a_branch_hides_what_is_below_it() {
        let tracks = |joint, branch| VisibilityTracks { joint, branch };
        let animation = PieceAnimation {
            visibility: BTreeMap::from([
                (0, tracks(Track::default(), still(0.0))),
                (2, tracks(still(1.0), Track::default())),
            ]),
            ..PieceAnimation::default()
        };
        let pose = piece().pose(&PieceMoment {
            animation: Some((&animation, 3.0)),
            ..PieceMoment::default()
        });
        assert_eq!(pose.visible, [false, false, true]);
    }
}
