use std::collections::BTreeSet;

use glam::{Quat, Vec3};

use super::MovedValue;
use super::key_choice::needed_keys;
use crate::animation::{FRAMES_PER_SECOND, VectorTrack};
use crate::interchange::NamedMovement;
use crate::skeleton::Joint;

/// What a movement does to a joint, frame after frame.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::interchange) struct JointFrames {
    /// What it changes.
    pub(in crate::interchange) value: MovedValue,
    /// What it is worth at each frame.
    pub(in crate::interchange) frames: Vec<Vec3>,
    /// The last frame, which can come before a whole one.
    length: f32,
}

impl JointFrames {
    /// What a movement does to a joint of its piece that is somewhere at rest.
    pub(in crate::interchange) fn all(movement: &NamedMovement, position: usize, joint: &Joint) -> Vec<Self> {
        let animation = movement.animation;
        let length = animation.length.max(0.0);
        let last = length.ceil() as u32;
        let frames = |value: MovedValue, sample: &dyn Fn(f32) -> Vec3| Self {
            value,
            frames: (0..=last)
                .map(|frame| sample((frame as f32).min(length)))
                .collect(),
            length,
        };
        let changes = |track: &&VectorTrack| track.axes.iter().any(|axis| !axis.keys.is_empty());
        let tracks = animation.joints.get(&position);
        let translations = tracks.map(|tracks| &tracks.translation).filter(changes);
        let turns = tracks.map(|tracks| &tracks.rotation).filter(changes);
        let sizes = tracks.map(|tracks| &tracks.scale).filter(changes);
        let path = animation.paths.get(&position);
        let mut all = Vec::new();
        if path.is_some() || translations.is_some() {
            all.push(frames(MovedValue::Translation, &|frame| {
                let place = path.and_then(|path| path.place(frame));
                let place = place.unwrap_or(joint.translation);
                translations.map_or(place, |track| track.sample(frame, place))
            }));
        }
        if let Some(turns) = turns {
            all.push(frames(MovedValue::Rotation, &|frame| {
                turns.sample(frame, joint.rotation)
            }));
        }
        if let Some(sizes) = sizes {
            all.push(frames(MovedValue::Scale, &|frame| {
                sizes.sample(frame, joint.scale)
            }));
        }
        all
    }

    /// The frames that are needed, so that straight lines between them give the others.
    ///
    /// The programs go straight from one turn to the next, or from the angles of one to those of the next.
    pub(in crate::interchange) fn needed(&self) -> Vec<usize> {
        let mut needed = BTreeSet::from_iter(needed_keys(&self.frames));
        if self.value == MovedValue::Rotation {
            needed.extend(needed_keys(&self.turns()));
        }
        needed.into_iter().collect()
    }

    /// The frames that are needed, with the last one, which tells how long the movement is.
    pub(in crate::interchange) fn needed_and_last(&self) -> Vec<usize> {
        let mut needed = self.needed();
        let last = self.frames.len().saturating_sub(1);
        if needed.last().is_some_and(|key| *key != last) {
            needed.push(last);
        }
        needed
    }

    /// The turns that the angles make, each one written the way that is the nearest to the one before.
    pub(in crate::interchange) fn turns(&self) -> Vec<Quat> {
        let mut before = Quat::IDENTITY;
        let turns = self.frames.iter().map(|angles| {
            let turn = Joint::rotation(*angles).normalize();
            before = if turn.dot(before) < 0.0 { -turn } else { turn };
            before
        });
        turns.collect()
    }

    /// When a frame is, in seconds.
    pub(in crate::interchange) fn moment(&self, frame: usize) -> f32 {
        (frame as f32).min(self.length) / FRAMES_PER_SECOND
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use glam::Affine3A;

    use super::*;
    use crate::animation::{Interpolation, JointTracks, Keyframe};
    use crate::scene::PieceAnimation;

    #[test]
    fn a_movement_that_ends_between_two_frames_is_written_until_there() {
        let joint = Joint {
            parent: None,
            part: 0,
            translation: Vec3::Y,
            rotation: Vec3::ZERO,
            scale: Vec3::ONE,
            inverse_bind: Affine3A::IDENTITY,
        };
        let key = |frame, value| Keyframe {
            frame,
            value,
            arriving: 0.0,
            leaving: 0.0,
            interpolation: Interpolation::Linear,
        };
        let mut tracks = JointTracks::default();
        tracks.translation.axes[0].keys = vec![key(0.0, 0.0), key(2.5, 5.0)];
        let animation = PieceAnimation {
            length: 2.5,
            joints: BTreeMap::from([(3, tracks)]),
            ..PieceAnimation::default()
        };
        let movement = NamedMovement {
            name: String::new(),
            piece: 0,
            animation: &animation,
        };
        assert!(JointFrames::all(&movement, 0, &joint).is_empty());
        let [frames] = &JointFrames::all(&movement, 3, &joint)[..] else {
            panic!("the place only");
        };
        assert_eq!(frames.value, MovedValue::Translation);
        assert_eq!(frames.frames.len(), 4);
        assert!(frames.frames[3].abs_diff_eq(Vec3::new(5.0, 1.0, 0.0), 1e-5));
        assert!((frames.moment(3) * FRAMES_PER_SECOND - 2.5).abs() < 1e-5);
    }
    #[test]
    fn a_turn_around_two_axes_keeps_what_neither_way_gives() {
        let turning = |to: Vec3| JointFrames {
            value: MovedValue::Rotation,
            frames: (0..=4).map(|frame| to * (frame as f32 / 4.0)).collect(),
            length: 4.0,
        };
        assert_eq!(turning(Vec3::X).needed(), [0, 4]);
        assert!(turning(Vec3::new(1.0, 1.0, 0.0)).needed().len() > 2);
        assert_eq!(turning(Vec3::ZERO).needed(), [0]);
        assert_eq!(turning(Vec3::ZERO).needed_and_last(), [0, 4]);
        assert_eq!(turning(Vec3::X).needed_and_last(), [0, 4]);
    }
}
