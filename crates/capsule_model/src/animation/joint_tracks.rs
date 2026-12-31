use glam::Vec3;

use super::Track;

const ROTATION_X: u8 = 1;
const ROTATION_Z: u8 = 3;
const TRANSLATION_X: u8 = 5;
const TRANSLATION_Z: u8 = 7;
const SCALE_X: u8 = 8;
const SCALE_Z: u8 = 10;

/// One track per axis.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VectorTrack {
    /// Tracks for X, Y and Z.
    pub axes: [Track; 3],
}

impl VectorTrack {
    /// Value at `frame`, axes without a track keeping the value of `rest`.
    #[must_use]
    pub fn sample(&self, frame: f32, rest: Vec3) -> Vec3 {
        let axis = |index: usize| self.axes[index].sample(frame).unwrap_or(rest[index]);
        Vec3::new(axis(0), axis(1), axis(2))
    }
}

/// Everything a clip does to one joint.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct JointTracks {
    /// Position relative to the parent.
    pub translation: VectorTrack,
    /// Angles around each axis, in radians.
    pub rotation: VectorTrack,
    /// Size relative to the parent.
    pub scale: VectorTrack,
}

impl JointTracks {
    /// Sorts tracks by the number of what they change.
    pub(crate) fn from_channels(channels: impl IntoIterator<Item = (u8, Track)>) -> Self {
        let mut tracks = Self::default();
        for (channel, track) in channels {
            if let Some(target) = tracks.channel(channel) {
                *target = track;
            }
        }
        tracks
    }

    /// The tracks, each with the number of what it changes.
    pub(crate) fn channels(&self) -> impl Iterator<Item = (u8, &Track)> {
        let vectors = [
            (ROTATION_X, &self.rotation),
            (TRANSLATION_X, &self.translation),
            (SCALE_X, &self.scale),
        ];
        vectors
            .into_iter()
            .flat_map(|(first, vector)| (first..).zip(&vector.axes))
    }

    fn channel(&mut self, number: u8) -> Option<&mut Track> {
        let axis = |first| usize::from(number - first);
        match number {
            ROTATION_X..=ROTATION_Z => Some(&mut self.rotation.axes[axis(ROTATION_X)]),
            TRANSLATION_X..=TRANSLATION_Z => Some(&mut self.translation.axes[axis(TRANSLATION_X)]),
            SCALE_X..=SCALE_Z => Some(&mut self.scale.axes[axis(SCALE_X)]),
            _ => None,
        }
    }
}
