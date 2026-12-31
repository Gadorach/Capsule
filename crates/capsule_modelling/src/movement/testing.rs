//! Movements the tests start from.

use std::collections::BTreeMap;

use capsule_model::animation::{Interpolation, JointTracks, Keyframe, Track, VectorTrack};
use capsule_model::scene::{MaterialAnimation, PieceAnimation};

/// The joint 1 of a part goes from 0 to 4 along X, then turns back to 2, in 10 frames.
pub(crate) fn sliding() -> PieceAnimation {
    let key = |frame, value| Keyframe {
        frame,
        value,
        arriving: 0.0,
        leaving: 0.0,
        interpolation: Interpolation::Linear,
    };
    let mut tracks = JointTracks::default();
    tracks.translation.axes[0].keys = vec![key(0.0, 0.0), key(5.0, 4.0), key(10.0, 2.0)];
    PieceAnimation {
        length: 10.0,
        joints: BTreeMap::from([(1, tracks)]),
        ..PieceAnimation::default()
    }
}

/// The material 0 goes from black to white, then to red, in 10 frames.
pub(crate) fn coloured() -> PieceAnimation {
    let key = |frame, value| Keyframe {
        frame,
        value,
        arriving: 0.0,
        leaving: 0.0,
        interpolation: Interpolation::Linear,
    };
    let track = |last| Track {
        keys: vec![key(0.0, 0.0), key(5.0, 1.0), key(10.0, last)],
    };
    let colour = VectorTrack {
        axes: [track(1.0), track(0.0), track(0.0)],
    };
    PieceAnimation {
        length: 10.0,
        materials: vec![MaterialAnimation {
            diffuse: colour.into(),
            ..MaterialAnimation::default()
        }],
        ..PieceAnimation::default()
    }
}
