use std::collections::BTreeMap;

use capsule_model::animation::JointTracks;
use capsule_model::scene::{PieceAnimation, PieceMoment, ScenePiece};
use capsule_model::skeleton::Joint;
use glam::Affine3A;

use crate::document::DocumentPart;
use crate::skeleton::{JointPlace, tracks_through};

/// The joints of a part of the model and those of a piece of a file that have the same names.
#[derive(Debug, Clone)]
pub(super) struct JointPairs<'a> {
    /// The part of the model.
    pub(super) part: &'a DocumentPart,
    /// The piece of the file.
    pub(super) piece: &'a ScenePiece,
    /// The joints of the piece, by the positions in the part of those they move.
    pub(super) joints: BTreeMap<usize, usize>,
}

impl JointPairs<'_> {
    /// What makes the joints of the part move as those of the file.
    ///
    /// The tracks of the file are taken as they are when the joints have the same places at rest.
    /// They are told again at every frame when a modelling program has turned the joints another way or has put something above them.
    pub(super) fn tracks(&self, animation: &PieceAnimation) -> BTreeMap<usize, JointTracks> {
        if self.is_alike_at_rest() {
            let joints = self.joints.iter();
            let tracks = joints.filter_map(|(own, other)| Some((*own, animation.joints.get(other)?.clone())));
            return tracks.collect();
        }
        let places = self.places(animation);
        let tracks = self.joints.keys().filter_map(|own| {
            let rest = JointPlace::of(&self.part.joints.get(*own)?.joint);
            Some((*own, tracks_through(places.get(*own)?, &rest)))
        });
        tracks
            .filter(|(_, tracks)| *tracks != JointTracks::default())
            .collect()
    }

    fn is_alike_at_rest(&self) -> bool {
        let is_same = |own: &Joint, other: &Joint| {
            let has_same_parent = match (own.parent, other.parent) {
                (None, None) => true,
                (Some(own), Some(other)) => self.joints.get(&own) == Some(&other),
                _ => false,
            };
            has_same_parent && JointPlace::of(own).is_near(&JointPlace::of(other))
        };
        self.joints.iter().all(|(own, other)| {
            let own = self.part.joints.get(*own);
            let other = self.piece.skeleton.joints.get(*other);
            own.zip(other)
                .is_some_and(|(own, other)| is_same(&own.joint, other))
        })
    }

    /// Where each joint of the part is from its parent at every frame, to follow the one of the file.
    fn places(&self, animation: &PieceAnimation) -> Vec<Vec<JointPlace>> {
        let still = PieceMoment::default();
        let own_rest = self.part.piece(0).pose(&still).joints;
        let other_rest = self.piece.pose(&still).joints;
        // From where a joint of the model is at rest to where the one of the file is.
        let gaps = self.joints.iter().filter_map(|(own, other)| {
            let gap = other_rest.get(*other)?.inverse() * *own_rest.get(*own)?;
            Some((*own, (*other, gap)))
        });
        let gaps: BTreeMap<_, _> = gaps.collect();
        let mut places: Vec<Vec<JointPlace>> = vec![Vec::new(); self.part.joints.len()];
        for frame in 0..=animation.length.max(0.0).round() as u32 {
            let pose = self.piece.pose(&PieceMoment {
                animation: Some((animation, frame as f32)),
                ..PieceMoment::default()
            });
            let mut from_model: Vec<Affine3A> = Vec::with_capacity(self.part.joints.len());
            for (own, (joint, places)) in self.part.joints.iter().zip(&mut places).enumerate() {
                let parent = joint.joint.parent.and_then(|parent| from_model.get(parent));
                let parent = parent.copied().unwrap_or(Affine3A::IDENTITY);
                let last = places.last().copied();
                let mut place = last.unwrap_or(JointPlace::of(&joint.joint));
                if let Some((other, gap)) = gaps.get(&own) {
                    let moved = parent.inverse() * pose.joints[*other] * *gap;
                    // Nothing says where a joint is under one that has no size.
                    if moved.is_finite() {
                        place = place.moved_to(moved);
                    }
                }
                from_model.push(parent * place.matrix());
                places.push(place);
            }
        }
        places
    }
}
