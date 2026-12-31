use std::collections::BTreeMap;

use glam::Vec3;

use super::JointTracks;

/// Frames of a clip in a second.
pub(crate) const FRAMES_PER_SECOND: f32 = 60.0;
/// Slot of the joint every other one depends on.
const ROOT_SLOT: usize = 0;

/// One movement of a skeleton.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AnimationClip {
    /// Moment of the last key, in frames.
    pub length: f32,
    /// Tracks of each joint, by joint slot.
    pub tracks: BTreeMap<usize, JointTracks>,
}

impl AnimationClip {
    /// How far the root goes from a frame to a later one, or nothing when the clip has gone back.
    #[must_use]
    pub fn root_movement(&self, from: f32, to: f32) -> Vec3 {
        let Some(root) = self.tracks.get(&ROOT_SLOT).filter(|_| from <= to) else {
            return Vec3::ZERO;
        };
        root.translation.sample(to, Vec3::ZERO) - root.translation.sample(from, Vec3::ZERO)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::animation::{Interpolation, Keyframe, Track, VectorTrack};

    #[test]
    fn the_root_moves_forward_but_not_back_to_the_start() {
        let key = |frame, value| Keyframe {
            frame,
            value,
            arriving: 0.0,
            leaving: 0.0,
            interpolation: Interpolation::Linear,
        };
        let forward = Track {
            keys: vec![key(0.0, 0.0), key(10.0, 50.0)],
        };
        let root = JointTracks {
            translation: VectorTrack {
                axes: [Track::default(), Track::default(), forward],
            },
            ..JointTracks::default()
        };
        let clip = AnimationClip {
            length: 10.0,
            tracks: BTreeMap::from([(ROOT_SLOT, root)]),
        };
        assert_eq!(clip.root_movement(2.0, 4.0), Vec3::Z * 10.0);
        assert_eq!(clip.root_movement(9.0, 1.0), Vec3::ZERO);
        assert_eq!(AnimationClip::default().root_movement(2.0, 4.0), Vec3::ZERO);
    }
}
