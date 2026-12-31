use capsule_model::animation::{ChannelKind, JointChannel, JointTracks, Track};
use capsule_model::scene::PieceAnimation;

use super::KeyProperty;

/// What a key belongs to: one of the numbers that a movement changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct KeyTrack {
    /// What the number is a part of.
    pub property: KeyProperty,
    /// Which of its numbers it is.
    pub axis: usize,
}

impl KeyTrack {
    /// Every number that a movement changes, those of a same thing following one another.
    pub fn all(animation: &PieceAnimation) -> impl Iterator<Item = Self> {
        let joints = animation.joints.keys().flat_map(|&joint| {
            ChannelKind::ALL
                .into_iter()
                .map(move |kind| KeyProperty::Joint { joint, kind })
        });
        let materials = animation.materials.iter().flat_map(|animation| {
            let material = animation.material;
            animation
                .properties()
                .map(move |property| KeyProperty::Material { material, property })
        });
        joints.chain(materials).flat_map(KeyProperty::tracks)
    }

    /// Its keys in a movement, if this one changes what it is a part of.
    #[must_use]
    pub fn found_in(self, animation: &PieceAnimation) -> Option<&Track> {
        match self.property {
            KeyProperty::Joint { joint, kind } => {
                let channel = JointChannel {
                    kind,
                    axis: self.axis,
                };
                Some(channel.track(animation.joints.get(&joint)?))
            }
            KeyProperty::Material { material, property } => {
                let tracks = property.tracks(animation.material(material)?);
                tracks.get(self.axis)
            }
        }
    }

    /// Its keys in a movement, to change them.
    ///
    /// There are none for a texture that the movement does not change yet.
    pub(crate) fn made_in(self, animation: &mut PieceAnimation) -> Option<&mut Track> {
        match self.property {
            KeyProperty::Joint { joint, kind } => {
                let channel = JointChannel {
                    kind,
                    axis: self.axis,
                };
                Some(channel.track_mut(animation.joints.entry(joint).or_default()))
            }
            KeyProperty::Material { material, property } => {
                let tracks = property.tracks_mut(animation.material_mut(material));
                tracks.get_mut(self.axis)
            }
        }
    }
}

/// Forgets the joints and the materials that have lost their keys, `tracks` being those that were changed.
pub(crate) fn forget_still(animation: &mut PieceAnimation, tracks: impl IntoIterator<Item = KeyTrack>) {
    let mut has_materials = false;
    for track in tracks {
        match track.property {
            KeyProperty::Joint { joint, .. } => {
                if animation.joints.get(&joint) == Some(&JointTracks::default()) {
                    animation.joints.remove(&joint);
                }
            }
            KeyProperty::Material { .. } => has_materials = true,
        }
    }
    if has_materials {
        animation.drop_still_materials();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::movement::testing::{coloured, sliding};

    #[test]
    fn a_movement_tells_what_it_changes() {
        let mut animation = sliding();
        animation.materials = coloured().materials;
        assert_eq!(KeyTrack::all(&animation).count(), 12);
        for track in KeyTrack::all(&animation).collect::<Vec<_>>() {
            let found = track.found_in(&animation).cloned();
            assert!(found.is_some());
            assert_eq!(track.made_in(&mut animation).cloned(), found);
        }
        assert_eq!(animation.joints.len(), 1);
    }

    #[test]
    fn what_has_no_key_any_more_is_forgotten() {
        let mut animation = sliding();
        animation.materials = coloured().materials;
        let tracks: Vec<_> = KeyTrack::all(&animation).collect();
        for track in &tracks {
            if let Some(track) = track.made_in(&mut animation) {
                track.keys.clear();
            }
        }
        forget_still(&mut animation, tracks);
        assert!(animation.joints.is_empty() && animation.materials.is_empty());
    }
}
