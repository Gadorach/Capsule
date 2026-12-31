use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::{MaterialTrackPlace, MovementOwner, TrackEdit, TrackPlace};
use crate::animation::{AnimationClip, JointChannel, JointTracks, Track};
use crate::edit::{Fingerprint, ModelEditError};
use crate::material::TexturePlacement;
use crate::scene::{MaterialAnimation, MaterialChannel, MaterialProperty, PieceAnimation};

/// What has been changed in a movement, or how one that is added is made.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct MovementEdit {
    /// The name the player has given it.
    pub name: Option<String>,
    /// The movement of the file that an added one starts as, if it starts as any.
    pub source: Option<MovementOwner>,
    /// The movement of the file as it was when it was made, unless it starts as none.
    pub made_on: Option<Fingerprint>,
    /// Whether it has been taken away.
    pub is_removed: bool,
    /// Its last frame, when it is not the one it had.
    pub length: Option<f32>,
    /// The joints that do not follow a curve any more.
    pub left_paths: BTreeSet<usize>,
    /// The tracks of the joints that have changed.
    pub tracks: BTreeMap<TrackPlace, TrackEdit>,
    /// What the movement of the file did to the materials when it was made, if it changes this.
    pub materials_made_on: Option<Fingerprint>,
    /// The tracks of the materials that have changed.
    pub material_tracks: BTreeMap<MaterialTrackPlace, TrackEdit>,
}

/// The tracks of the joints of a movement: by their positions in the part, or by their slots in those of a body.
type Tracks = BTreeMap<usize, JointTracks>;

impl MovementEdit {
    /// What goes from a movement of a part to another one.
    ///
    /// Only what the joints and the materials do is compared, the curves of the joints being either left or kept.
    #[must_use]
    pub fn between(old: &PieceAnimation, new: &PieceAnimation) -> Self {
        let left = old.paths.keys().filter(|joint| !new.paths.contains_key(joint));
        let material_tracks = changed_material_tracks(old, new);
        let is_material_changed = !material_tracks.is_empty();
        Self {
            materials_made_on: is_material_changed.then(|| Fingerprint::of_materials(&old.materials)),
            material_tracks,
            length: (old.length != new.length).then_some(new.length),
            left_paths: left.copied().collect(),
            tracks: changed_tracks(&old.joints, &new.joints),
            ..Self::default()
        }
    }

    /// Whether it changes nothing.
    #[must_use]
    pub fn is_none(&self) -> bool {
        *self == Self::default()
    }

    /// The movement of a part that it makes, `old` being the one of the file it starts as.
    ///
    /// `placement` is how a texture of a material is placed when it does not move, from their positions.
    pub(in crate::edit) fn animation(
        &self,
        movement: MovementOwner,
        old: Option<&PieceAnimation>,
        placement: impl Fn(usize, usize) -> TexturePlacement,
    ) -> Result<PieceAnimation, ModelEditError> {
        self.check(movement, old.map(|old| &old.joints))?;
        if let Some(mark) = self.materials_made_on {
            let materials = old.map_or(&[][..], |old| &old.materials);
            if mark != Fingerprint::of_materials(materials) {
                return Err(ModelEditError::OtherMovement { movement });
            }
        }
        let mut changed = old.filter(|_| !self.is_removed).cloned().unwrap_or_default();
        if !self.is_removed {
            changed.length = self.length.unwrap_or(changed.length);
            changed.paths.retain(|joint, _| !self.left_paths.contains(joint));
            self.change(movement, &mut changed.joints)?;
            self.change_materials(movement, &mut changed, placement)?;
        }
        Ok(changed)
    }

    /// The movement of a body that it makes, unless it has been taken away.
    pub(in crate::edit) fn clip(
        &self,
        movement: MovementOwner,
        old: Option<&AnimationClip>,
    ) -> Result<Option<AnimationClip>, ModelEditError> {
        self.check(movement, old.map(|old| &old.tracks))?;
        if self.is_removed {
            return Ok(None);
        }
        let mut changed = old.cloned().unwrap_or_default();
        changed.length = self.length.unwrap_or(changed.length);
        self.change(movement, &mut changed.tracks)?;
        Ok(Some(changed))
    }

    fn check(&self, movement: MovementOwner, old: Option<&Tracks>) -> Result<(), ModelEditError> {
        if self.made_on == old.map(Fingerprint::of_tracks) {
            Ok(())
        } else {
            Err(ModelEditError::OtherMovement { movement })
        }
    }

    /// Changes the tracks of a movement.
    fn change(&self, movement: MovementOwner, tracks: &mut Tracks) -> Result<(), ModelEditError> {
        for (place, edit) in &self.tracks {
            let joint = tracks.entry(place.joint).or_default();
            let track = place.channel.track_mut(joint);
            let changed = edit.apply(track);
            *track = changed.map_err(|source| ModelEditError::Movement { movement, source })?;
        }
        tracks.retain(|_, tracks| *tracks != JointTracks::default());
        Ok(())
    }

    /// Changes the tracks of the materials of a movement.
    fn change_materials(
        &self,
        movement: MovementOwner,
        animation: &mut PieceAnimation,
        placement: impl Fn(usize, usize) -> TexturePlacement,
    ) -> Result<(), ModelEditError> {
        for (MaterialTrackPlace { material, channel }, edit) in &self.material_tracks {
            let changed = animation.material_mut(*material);
            if let MaterialProperty::Layer { layer, .. } = channel.property {
                changed.layer_mut(layer, placement(*material, layer));
            }
            let Some(track) = channel.track_mut(changed) else {
                continue;
            };
            let changed = edit.apply(track);
            *track = changed.map_err(|source| ModelEditError::Movement { movement, source })?;
        }
        if !self.material_tracks.is_empty() {
            animation.drop_still_materials();
        }
        Ok(())
    }
}

/// What goes from the tracks of a movement to others.
fn changed_tracks(old: &Tracks, new: &Tracks) -> BTreeMap<TrackPlace, TrackEdit> {
    let none = JointTracks::default();
    let joints: BTreeSet<_> = old.keys().chain(new.keys()).copied().collect();
    let pairs = joints.into_iter().map(|joint| {
        let [old, new] = [old, new].map(|tracks| tracks.get(&joint).unwrap_or(&none));
        (joint, old, new)
    });
    let tracks = pairs
        .filter(|(_, old, new)| old != new)
        .flat_map(|(joint, old, new)| {
            JointChannel::all().map(move |channel| {
                let edit = TrackEdit::between(channel.track(old), channel.track(new));
                (TrackPlace { joint, channel }, edit)
            })
        });
    tracks.filter(|(_, edit)| !edit.is_none()).collect()
}

/// What goes from the tracks of the materials of a movement to those of another one.
fn changed_material_tracks(
    old: &PieceAnimation,
    new: &PieceAnimation,
) -> BTreeMap<MaterialTrackPlace, TrackEdit> {
    if old.materials == new.materials {
        return BTreeMap::new();
    }
    let (still, empty) = (MaterialAnimation::default(), Track::default());
    let mut changed = BTreeMap::new();
    let materials = old.materials.iter().chain(&new.materials);
    for material in materials
        .map(|animation| animation.material)
        .collect::<BTreeSet<_>>()
    {
        let pair = [old, new].map(|movement| movement.material(material).unwrap_or(&still));
        let [old, new] = pair;
        let properties: BTreeSet<_> = pair.into_iter().flat_map(MaterialAnimation::properties).collect();
        for property in properties {
            let count = pair
                .map(|animation| property.tracks(animation).len())
                .into_iter()
                .max();
            for axis in 0..count.unwrap_or_default() {
                let channel = MaterialChannel { property, axis };
                let [old, new] = [old, new].map(|animation| channel.track(animation).unwrap_or(&empty));
                changed.insert(
                    MaterialTrackPlace { material, channel },
                    TrackEdit::between(old, new),
                );
            }
        }
    }
    changed.retain(|_, edit| !edit.is_none());
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::animation::{ClipKey, Interpolation, Keyframe};
    use crate::edit::TrackEditError;

    const MOVEMENT: MovementOwner = MovementOwner::Part { part: 0, index: 2 };

    fn animation(joint: usize, value: f32) -> PieceAnimation {
        let mut tracks = JointTracks::default();
        tracks.rotation.axes[2].keys.push(Keyframe {
            frame: 3.0,
            value,
            arriving: 0.0,
            leaving: 0.0,
            interpolation: Interpolation::Hold,
        });
        PieceAnimation {
            length: 3.0 + value,
            joints: [(joint, tracks)].into(),
            ..PieceAnimation::default()
        }
    }

    fn placement(_: usize, _: usize) -> TexturePlacement {
        TexturePlacement::default()
    }

    fn edit(old: &PieceAnimation, new: &PieceAnimation) -> MovementEdit {
        MovementEdit {
            made_on: Some(Fingerprint::of_tracks(&old.joints)),
            ..MovementEdit::between(old, new)
        }
    }

    #[test]
    fn joints_gain_and_lose_their_tracks() {
        let (old, new) = (animation(1, 0.5), animation(4, 2.0));
        let edit = edit(&old, &new);
        assert_eq!((edit.tracks.len(), edit.length), (2, Some(5.0)));
        assert_eq!(edit.animation(MOVEMENT, Some(&old), placement).as_ref(), Ok(&new));
        assert!(MovementEdit::between(&old, &old).is_none());
        let refused = edit.animation(MOVEMENT, Some(&new), placement);
        assert_eq!(refused, Err(ModelEditError::OtherMovement { movement: MOVEMENT }));
    }

    #[test]
    fn materials_gain_and_lose_their_tracks() {
        let track = |value| animation(0, value).joints.remove(&0).expect("a joint").rotation;
        let amount = |value| track(value).axes[2].clone();
        let [mut old, mut new] = [0.0, 0.5].map(|value| animation(1, value));
        old.material_mut(3).diffuse = track(0.25).into();
        old.material_mut(3).layer_mut(0, placement(3, 0)).amount = amount(1.0);
        new.material_mut(3).diffuse = track(0.75).into();
        new.material_mut(1).layer_mut(2, placement(1, 2)).amount = amount(0.5);
        let forth = edit(&old, &new);
        assert_eq!(forth.material_tracks.len(), 3);
        assert_eq!(
            forth.animation(MOVEMENT, Some(&old), placement).as_ref(),
            Ok(&new)
        );
        let back = edit(&new, &old);
        assert_eq!(back.animation(MOVEMENT, Some(&new), placement).as_ref(), Ok(&old));
        let mut other = old.clone();
        other.material_mut(3).transparency = amount(1.0);
        assert_eq!(
            forth.animation(MOVEMENT, Some(&other), placement),
            Err(ModelEditError::OtherMovement { movement: MOVEMENT })
        );
        let joints = MovementEdit::between(
            &old,
            &PieceAnimation {
                length: 9.0,
                ..old.clone()
            },
        );
        assert_eq!((joints.materials_made_on, joints.length), (None, Some(9.0)));
    }

    #[test]
    fn a_movement_that_is_added_starts_as_nothing_and_one_that_leaves_stops() {
        let new = animation(4, 2.0);
        let added = MovementEdit::between(&PieceAnimation::default(), &new);
        assert_eq!(added.animation(MOVEMENT, None, placement).as_ref(), Ok(&new));
        let removed = MovementEdit {
            is_removed: true,
            ..edit(&new, &new)
        };
        assert_eq!(
            removed.animation(MOVEMENT, Some(&new), placement),
            Ok(PieceAnimation::default())
        );
        let clip = AnimationClip {
            length: new.length,
            tracks: new.joints.clone(),
        };
        let body = MovementOwner::Body(ClipKey { group: 1, index: 0 });
        assert_eq!(removed.clip(body, Some(&clip)), Ok(None));
        assert_eq!(added.clip(body, None), Ok(Some(clip)));
    }

    #[test]
    fn a_key_that_is_not_there_is_told_with_its_movement() {
        let old = animation(1, 0.5);
        let mut edit = edit(&old, &PieceAnimation::default());
        for track in edit.tracks.values_mut() {
            track.removed = [7].into();
        }
        assert_eq!(
            edit.animation(MOVEMENT, Some(&old), placement),
            Err(ModelEditError::Movement {
                movement: MOVEMENT,
                source: TrackEditError::MissingKey { key: 7 },
            })
        );
    }
}
