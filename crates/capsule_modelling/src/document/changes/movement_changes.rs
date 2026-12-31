use std::collections::BTreeMap;
use std::sync::Arc;

use capsule_model::animation::AnimationSet;
use capsule_model::edit::{
    FIRST_ADDED_SLOT, Fingerprint, ModelEdit, ModelEditError, MovementEdit, MovementOwner, TrackPlace,
};
use capsule_model::scene::{BodyMotion, PieceAnimation, ScenePiece};
use capsule_model::skeleton::Skeleton;

use crate::document::model_document::body_movement;
use crate::document::{DocumentMovement, ModelDocument, NamedClip};

impl ModelDocument {
    /// The model with what was changed in the movements of its body before, `edit` being about their file.
    ///
    /// # Errors
    /// Fails when the changes were made on other movements.
    pub fn resume_clips(&self, edit: &ModelEdit) -> Result<Self, ModelEditError> {
        let clips = self
            .base_clips
            .iter()
            .map(|named| (named.key, named.clip.clone()));
        let mut set = AnimationSet {
            clips: clips.collect(),
            names: BTreeMap::new(),
        };
        edit.apply_to_clips(&mut set)?;
        let skeleton = Skeleton {
            joints: Vec::new(),
            slots: self.slots(),
        };
        let mut document = self.clone();
        for (owner, change) in &edit.movements {
            let MovementOwner::Body(key) = *owner else {
                continue;
            };
            let named = NamedClip {
                key,
                name: change.name.clone(),
                clip: set.clips.remove(&key).unwrap_or_default(),
            };
            document.resume_movement(body_movement(&named, &skeleton), change);
        }
        Ok(document)
    }

    /// Gives the parts the movements they had, `pieces` being those of the model once changed.
    pub(super) fn resume_movements(
        &mut self,
        edits: &BTreeMap<MovementOwner, MovementEdit>,
        pieces: &[ScenePiece],
    ) {
        for (owner, change) in edits {
            let MovementOwner::Part { part, index } = *owner else {
                continue;
            };
            let animation = pieces.get(part).and_then(|piece| piece.animations.get(index));
            let movement = DocumentMovement {
                name: change.name.clone(),
                owner: *owner,
                animation: animation.cloned().unwrap_or_default(),
                motion: BodyMotion::default(),
                source: None,
                is_removed: false,
            };
            self.resume_movement(movement, change);
        }
    }

    /// Puts a movement in the place of the one that is the same in the file, or adds it.
    fn resume_movement(&mut self, movement: DocumentMovement, change: &MovementEdit) {
        let own = self.movements.iter_mut().find(|own| own.owner == movement.owner);
        let Some(own) = own else {
            self.movements.push(Arc::new(DocumentMovement {
                source: change.source,
                ..movement
            }));
            return;
        };
        *own = Arc::new(DocumentMovement {
            name: movement.name.or_else(|| own.name.clone()),
            // What is taken away stays as it was, so that it can come back.
            animation: if change.is_removed {
                own.animation.clone()
            } else {
                movement.animation
            },
            motion: own.motion,
            owner: movement.owner,
            source: None,
            is_removed: change.is_removed,
        });
    }

    /// What has been changed in the movements of the parts since the file.
    pub(super) fn movement_changes(&self) -> BTreeMap<MovementOwner, MovementEdit> {
        let animations = |owner: MovementOwner| match owner {
            MovementOwner::Part { part, index } => {
                let animation = self.base.pieces.get(part)?.animations.get(index)?;
                let mark = Fingerprint::of_tracks(&animation.joints);
                Some((None, animation.clone(), mark))
            }
            MovementOwner::Body(_) => None,
        };
        let own = self
            .movements
            .iter()
            .filter(|movement| matches!(movement.owner, MovementOwner::Part { .. }));
        own.filter_map(|movement| changed_movement(movement, animations))
            .collect()
    }

    /// What has been changed in the movements of the body since their file.
    #[must_use]
    pub fn clip_changes(&self) -> ModelEdit {
        let clips = |owner: MovementOwner| match owner {
            MovementOwner::Body(key) => {
                let named = self.base_clips.iter().find(|named| named.key == key)?;
                let mark = Fingerprint::of_tracks(&named.clip.tracks);
                let movement = body_movement(named, &self.base.model.skeleton);
                Some((named.name.as_ref(), movement.animation, mark))
            }
            MovementOwner::Part { .. } => None,
        };
        let slots = self.slots();
        let own = self
            .movements
            .iter()
            .filter(|movement| matches!(movement.owner, MovementOwner::Body(_)));
        let changes = own.filter_map(|movement| changed_movement(movement, clips));
        let changes = changes.map(|(owner, edit)| {
            let tracks = edit.tracks.into_iter();
            let tracks = tracks.filter_map(|(place, track)| {
                let joint = *slots.get(place.joint)?;
                Some((TrackPlace { joint, ..place }, track))
            });
            let tracks = tracks.collect();
            (owner, MovementEdit { tracks, ..edit })
        });
        ModelEdit {
            movements: changes.collect(),
            ..ModelEdit::default()
        }
    }

    /// The slots of the joints of the body, those that have been added having their own.
    fn slots(&self) -> Vec<usize> {
        let mut slots = self.base.model.skeleton.slots.clone();
        let count = self.parts.first().map_or(0, |body| body.joints.len());
        let added = count.saturating_sub(slots.len());
        slots.extend((FIRST_ADDED_SLOT..).take(added));
        slots
    }
}

/// What goes from the movement of the file to what it is now, if it has changed.
///
/// `of_file` gives the name, what it does and the mark of a movement of the file.
fn changed_movement<'a>(
    movement: &DocumentMovement,
    of_file: impl Fn(MovementOwner) -> Option<(Option<&'a String>, PieceAnimation, Fingerprint)>,
) -> Option<(MovementOwner, MovementEdit)> {
    let own = of_file(movement.owner);
    let is_added = own.is_none();
    if is_added && movement.is_removed {
        return None;
    }
    let source = movement.source.filter(|_| is_added);
    let file = own.or_else(|| of_file(source?));
    let (name, animation, mark) = match file {
        Some((name, animation, mark)) => (name, animation, Some(mark)),
        None => (None, PieceAnimation::default(), None),
    };
    let name = movement.name.clone().filter(|own| is_added || Some(own) != name);
    let edit = if movement.is_removed {
        MovementEdit {
            is_removed: true,
            ..MovementEdit::default()
        }
    } else {
        MovementEdit::between(&animation, &movement.animation)
    };
    if !is_added && edit.is_none() && name.is_none() {
        return None;
    }
    let edit = MovementEdit {
        name,
        source: source.filter(|_| mark.is_some()),
        made_on: mark,
        ..edit
    };
    Some((movement.owner, edit))
}

#[cfg(test)]
mod tests {
    use capsule_model::animation::{AnimationClip, ClipKey, Interpolation, JointTracks, Keyframe};

    use super::*;
    use crate::document::testing::two_parts;

    const RUN: MovementOwner = MovementOwner::Body(ClipKey { group: 0, index: 0 });
    const COPY: MovementOwner = MovementOwner::Body(ClipKey { group: 0, index: 1 });
    const OWN: MovementOwner = MovementOwner::Part { part: 1, index: 0 };

    fn tracks(value: f32) -> JointTracks {
        let mut tracks = JointTracks::default();
        tracks.rotation.axes[0].keys.push(Keyframe {
            frame: 0.0,
            value,
            arriving: 0.0,
            leaving: 0.0,
            interpolation: Interpolation::Linear,
        });
        tracks
    }

    /// The two parts, the body having a movement that also names a joint the model does not have.
    fn document() -> ModelDocument {
        let parts = two_parts();
        let clip = NamedClip {
            key: ClipKey { group: 0, index: 0 },
            name: Some("run".to_owned()),
            clip: AnimationClip {
                length: 10.0,
                tracks: [(1, tracks(1.0)), (9, tracks(3.0))].into(),
            },
        };
        ModelDocument::open(capsule_model::scene::SceneFile::clone(&parts.base), vec![clip])
    }

    #[test]
    fn movements_that_are_opened_again_are_those_that_were_left() {
        let file = document();
        assert!(file.clip_changes().is_none() && file.movement_changes().is_empty());
        let mut document = file.clone();
        let mut copy = DocumentMovement::clone(&document.movements[0]);
        copy.owner = COPY;
        copy.source = Some(RUN);
        copy.name = Some("hop".to_owned());
        copy.animation.joints.insert(1, tracks(2.0));
        document.movements.push(Arc::new(copy));
        Arc::make_mut(&mut document.movements[0]).is_removed = true;
        document.movements.push(Arc::new(DocumentMovement {
            name: None,
            owner: OWN,
            animation: PieceAnimation {
                length: 4.0,
                joints: [(0, tracks(5.0))].into(),
                ..PieceAnimation::default()
            },
            motion: BodyMotion::default(),
            source: None,
            is_removed: false,
        }));
        let (clips, model) = (document.clip_changes(), document.changes());
        assert_eq!(clips.movements.keys().copied().collect::<Vec<_>>(), [RUN, COPY]);
        assert_eq!(model.movements.keys().copied().collect::<Vec<_>>(), [OWN]);
        let resumed = file.resume_clips(&clips).expect("the same movements");
        let resumed = resumed.resume(&model).expect("the same model");
        assert!(resumed.is_same(&document));
        assert_eq!(
            (resumed.clip_changes(), resumed.changes()),
            (clips.clone(), model)
        );
        let mut set = AnimationSet {
            clips: file
                .base_clips
                .iter()
                .map(|named| (named.key, named.clip.clone()))
                .collect(),
            names: BTreeMap::new(),
        };
        clips.apply_to_clips(&mut set).expect("the same movements");
        let [(_, clip)] = &set.clips.into_iter().collect::<Vec<_>>()[..] else {
            panic!("a single movement");
        };
        assert_eq!(clip.tracks, [(1, tracks(2.0)), (9, tracks(3.0))].into());
    }
}
