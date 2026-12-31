use serde::{Deserialize, Serialize};

use super::{ChannelKind, JointTracks, Track, VectorTrack};

/// Axes of the space.
const AXES: usize = 3;

/// One of the numbers that a movement changes of a joint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "UncheckedChannel")]
pub struct JointChannel {
    /// What it is.
    pub kind: ChannelKind,
    /// The axis: 0 for X, 1 for Y and 2 for Z.
    pub axis: usize,
}

/// A channel whose axis may not exist.
#[derive(Debug, Clone, Copy, Deserialize)]
struct UncheckedChannel {
    kind: ChannelKind,
    axis: usize,
}

impl TryFrom<UncheckedChannel> for JointChannel {
    type Error = String;

    fn try_from(UncheckedChannel { kind, axis }: UncheckedChannel) -> Result<Self, Self::Error> {
        if axis < AXES {
            Ok(Self { kind, axis })
        } else {
            Err(format!("a joint has no axis {axis}"))
        }
    }
}

impl JointChannel {
    /// Every number a movement can change.
    pub fn all() -> impl Iterator<Item = Self> {
        ChannelKind::ALL.into_iter().flat_map(Self::of)
    }

    /// The three numbers of something a movement changes.
    pub fn of(kind: ChannelKind) -> impl Iterator<Item = Self> {
        (0..AXES).map(move |axis| Self { kind, axis })
    }

    /// Its keys.
    #[must_use]
    pub fn track(self, tracks: &JointTracks) -> &Track {
        let vector: &VectorTrack = match self.kind {
            ChannelKind::Position => &tracks.translation,
            ChannelKind::Rotation => &tracks.rotation,
            ChannelKind::Size => &tracks.scale,
        };
        &vector.axes[self.axis]
    }

    /// Its keys, to change them.
    pub const fn track_mut(self, tracks: &mut JointTracks) -> &mut Track {
        let vector = match self.kind {
            ChannelKind::Position => &mut tracks.translation,
            ChannelKind::Rotation => &mut tracks.rotation,
            ChannelKind::Size => &mut tracks.scale,
        };
        &mut vector.axes[self.axis]
    }
}
