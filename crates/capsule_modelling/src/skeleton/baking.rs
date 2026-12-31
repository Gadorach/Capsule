use capsule_model::animation::{Interpolation, JointTracks, Keyframe, Track, VectorTrack};
use capsule_model::scene::{PieceAnimation, PieceMoment};
use glam::{Affine3A, Vec3};

use super::JointPlace;
use crate::document::DocumentPart;

/// Largest difference between two values of a track that are the same.
const STILL: f32 = 1.0e-4;

/// Makes a joint that has another parent move as it did, `after` being the part with this parent.
///
/// Its movement is told again at every frame, unless it does not move from its parent.
pub(crate) fn keep_movement(
    animation: &mut PieceAnimation,
    before: &DocumentPart,
    after: &DocumentPart,
    joint: usize,
) {
    let Some(rest) = after.joints.get(joint) else {
        return;
    };
    let piece = before.piece(0);
    let mut last = JointPlace::of(&rest.joint);
    let first = last;
    let frames = 0..=animation.length.max(0.0).round() as u32;
    let places: Vec<_> = frames
        .map(|frame| {
            let pose = piece.pose(&PieceMoment {
                animation: Some((animation, frame as f32)),
                ..PieceMoment::default()
            });
            let parent = rest.joint.parent.and_then(|parent| pose.joints.get(parent));
            let parent = parent.copied().unwrap_or(Affine3A::IDENTITY);
            let own = pose.joints.get(joint).copied().unwrap_or(Affine3A::IDENTITY);
            last = last.moved_to(parent.inverse() * own);
            last
        })
        .collect();
    animation.paths.remove(&joint);
    let tracks = tracks_through(&places, &first);
    if tracks == JointTracks::default() {
        animation.joints.remove(&joint);
    } else {
        animation.joints.insert(joint, tracks);
    }
}

/// The tracks that put a joint in a place at every frame, those of what stays as it is at rest being empty.
pub(crate) fn tracks_through(places: &[JointPlace], rest: &JointPlace) -> JointTracks {
    let track = |number: fn(&JointPlace) -> Vec3| VectorTrack {
        axes: [0, 1, 2].map(|axis| {
            let values = places.iter().map(|place| number(place)[axis]);
            let moves = values
                .clone()
                .any(|value| (value - number(rest)[axis]).abs() > STILL);
            let keys = values.zip(0_u32..).map(|(value, frame)| Keyframe {
                frame: frame as f32,
                value,
                arriving: 0.0,
                leaving: 0.0,
                interpolation: Interpolation::Linear,
            });
            Track {
                keys: if moves { keys.collect() } else { Vec::new() },
            }
        }),
    };
    JointTracks {
        translation: track(|place| place.translation),
        rotation: track(|place| place.rotation),
        scale: track(|place| place.scale),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::document::testing::two_parts;

    /// The joint 1 of a part goes along X, and the joint 2 is below it.
    fn moving() -> (PieceAnimation, DocumentPart, DocumentPart) {
        let mut before = DocumentPart::clone(&two_parts().parts[0]);
        before.joints.push(before.joints[1].clone());
        before.joints[2].joint.parent = Some(1);
        let mut after = before.clone();
        after.joints[2].joint.parent = Some(0);
        after.joints[2].joint.translation = Vec3::Y * 2.0;
        let key = |frame, value| Keyframe {
            frame,
            value,
            arriving: 0.0,
            leaving: 0.0,
            interpolation: Interpolation::Linear,
        };
        let mut tracks = JointTracks::default();
        tracks.translation.axes[0].keys = vec![key(0.0, 0.0), key(4.0, 8.0)];
        let animation = PieceAnimation {
            length: 4.0,
            joints: BTreeMap::from([(1, tracks)]),
            ..PieceAnimation::default()
        };
        (animation, before, after)
    }

    #[test]
    fn a_joint_with_another_parent_moves_as_it_did() {
        let (mut animation, before, after) = moving();
        let place = |part: &DocumentPart, animation: &PieceAnimation, frame| {
            let moment = PieceMoment {
                animation: Some((animation, frame)),
                ..PieceMoment::default()
            };
            Vec3::from(part.piece(0).pose(&moment).joints[2].translation)
        };
        let old = place(&before, &animation, 3.0);
        assert_eq!(old, Vec3::new(6.0, 2.0, 0.0));
        keep_movement(&mut animation, &before, &after, 2);
        assert_eq!(place(&after, &animation, 3.0), old);
        let own = &animation.joints[&2];
        assert_eq!(
            own.translation.axes.each_ref().map(|track| track.keys.len()),
            [5, 0, 0]
        );
    }

    #[test]
    fn a_joint_that_does_not_move_has_no_track() {
        let (mut animation, before, after) = moving();
        animation.joints.clear();
        keep_movement(&mut animation, &before, &after, 2);
        assert!(animation.joints.is_empty());
    }
}
