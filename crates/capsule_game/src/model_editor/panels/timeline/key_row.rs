use std::collections::BTreeSet;

use capsule_model::animation::{JointChannel, Track};
use capsule_model::scene::{MaterialAnimation, MaterialProperty, PieceAnimation, RootMotion};
use capsule_modelling::movement::{KeyOwner, KeyPlace, KeyProperty, KeyTrack};

/// Position of the joint that carries the others.
const ROOT: usize = 0;

/// A line of the keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum KeyRow {
    /// Every key.
    All,
    /// Those of a joint or of a material.
    Owner(KeyOwner),
    /// Those of something of a material.
    Property(KeyProperty),
    /// Those of one of the numbers of a joint.
    Number(KeyTrack),
}

impl KeyRow {
    /// The lines of a movement: one for each joint and material that is selected, or for each one that has keys when
    /// none is.
    ///
    /// What is changed of a joint or of a material is listed when it is alone.
    pub(super) fn of(animation: &PieceAnimation, selected: &BTreeSet<KeyOwner>) -> Vec<Self> {
        let owners: BTreeSet<_> = if selected.is_empty() {
            let tracks = KeyTrack::all(animation);
            tracks.map(|track| track.property.owner()).collect()
        } else {
            selected.clone()
        };
        let mut rows = vec![Self::All];
        rows.extend(owners.iter().copied().map(Self::Owner));
        if owners.len() == 1 {
            rows.extend(owners.into_iter().flat_map(|owner| details(animation, owner)));
        }
        rows
    }

    /// The joint or the material whose keys are on this line.
    pub(super) const fn owner(self) -> Option<KeyOwner> {
        match self {
            Self::All => None,
            Self::Owner(owner) => Some(owner),
            Self::Property(property) => Some(property.owner()),
            Self::Number(track) => Some(track.property.owner()),
        }
    }

    /// Whether the game follows any of its keys, `root` being what it does with the first joint.
    pub(super) fn is_played(self, root: RootMotion) -> bool {
        match self {
            Self::Owner(KeyOwner::Joint(ROOT)) => root != RootMotion::Still,
            Self::Number(KeyTrack {
                property: KeyProperty::Joint { joint: ROOT, kind },
                ..
            }) => root.plays(kind),
            Self::All | Self::Owner(_) | Self::Property(_) | Self::Number(_) => true,
        }
    }

    /// Whether a key is on this line.
    pub(super) fn has(self, key: &KeyPlace) -> bool {
        self.has_track(key.track)
    }

    /// The tracks whose keys are on this line, with what each one changes.
    pub(super) fn tracks(self, animation: &PieceAnimation) -> impl Iterator<Item = (KeyTrack, &Track)> {
        let tracks = KeyTrack::all(animation).filter(move |track| self.has_track(*track));
        tracks.filter_map(|track| Some((track, track.found_in(animation)?)))
    }

    fn has_track(self, track: KeyTrack) -> bool {
        match self {
            Self::All => true,
            Self::Owner(owner) => track.property.owner() == owner,
            Self::Property(property) => track.property == property,
            Self::Number(own) => track == own,
        }
    }
}

/// The lines of what a movement can change of a joint, or of what it changes of a material and of its look.
fn details(animation: &PieceAnimation, owner: KeyOwner) -> Vec<KeyRow> {
    match owner {
        KeyOwner::Joint(joint) => JointChannel::all()
            .map(|JointChannel { kind, axis }| {
                KeyRow::Number(KeyTrack {
                    property: KeyProperty::Joint { joint, kind },
                    axis,
                })
            })
            .collect(),
        KeyOwner::Material(material) => {
            let changed = animation.material(material).into_iter();
            let changed = changed.flat_map(MaterialAnimation::properties);
            let properties: BTreeSet<_> = MaterialProperty::OWN.into_iter().chain(changed).collect();
            let properties = properties.into_iter();
            properties
                .map(|property| KeyRow::Property(KeyProperty::Material { material, property }))
                .collect()
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use capsule_model::animation::{ChannelKind, Interpolation, JointTracks, Keyframe};
    use capsule_model::material::TexturePlacement;
    use capsule_model::scene::LayerProperty;
    use capsule_modelling::movement::Moment;

    use super::*;

    fn key() -> Keyframe {
        Keyframe {
            frame: 4.0,
            value: 1.0,
            arriving: 0.0,
            leaving: 0.0,
            interpolation: Interpolation::Linear,
        }
    }

    fn animation() -> PieceAnimation {
        let mut tracks = JointTracks::default();
        tracks.rotation.axes[1].keys.push(key());
        PieceAnimation {
            length: 4.0,
            joints: BTreeMap::from([(2, tracks.clone()), (5, tracks)]),
            ..PieceAnimation::default()
        }
    }

    fn joint(joint: usize) -> KeyRow {
        KeyRow::Owner(KeyOwner::Joint(joint))
    }

    const fn number(joint: usize, kind: ChannelKind, axis: usize) -> KeyTrack {
        KeyTrack {
            property: KeyProperty::Joint { joint, kind },
            axis,
        }
    }

    #[test]
    fn a_joint_that_is_alone_shows_its_numbers() {
        let rows = |selected: &[usize]| {
            let selected = selected.iter().map(|joint| KeyOwner::Joint(*joint));
            KeyRow::of(&animation(), &selected.collect())
        };
        assert_eq!(rows(&[]), [KeyRow::All, joint(2), joint(5)]);
        assert_eq!(rows(&[1, 2]), [KeyRow::All, joint(1), joint(2)]);
        assert_eq!(rows(&[5]).len(), 11);
    }

    #[test]
    fn a_material_shows_its_look_and_what_moves_of_its_textures() {
        let mut animation = animation();
        let changed = animation.material_mut(7);
        changed.diffuse.channels.axes[0].keys.push(key());
        let layer = changed.layer_mut(1, TexturePlacement::default());
        layer.amount.keys.push(key());
        let material = KeyRow::Owner(KeyOwner::Material(7));
        let rows = |selected: &[KeyOwner]| KeyRow::of(&animation, &selected.iter().copied().collect());
        assert_eq!(rows(&[]), [KeyRow::All, joint(2), joint(5), material]);
        let alone = rows(&[KeyOwner::Material(7)]);
        assert_eq!((alone.len(), alone[1]), (7, material));
        let property = MaterialProperty::Layer {
            layer: 1,
            property: LayerProperty::Amount,
        };
        let amount = KeyRow::Property(KeyProperty::Material {
            material: 7,
            property,
        });
        assert_eq!((alone[6], amount.owner()), (amount, Some(KeyOwner::Material(7))));
        let count = |row: KeyRow| {
            row.tracks(&animation)
                .map(|(_, track)| track.keys.len())
                .sum::<usize>()
        };
        assert_eq!([material, amount, alone[2], alone[3]].map(count), [2, 1, 1, 0]);
        // One that nothing changes yet can be given keys.
        assert_eq!(rows(&[KeyOwner::Material(3)]).len(), 6);
    }

    #[test]
    fn the_lines_of_a_root_that_stays_do_nothing() {
        let channel = |joint, kind| KeyRow::Number(number(joint, kind, 0));
        let rows = [
            KeyRow::All,
            joint(0),
            channel(0, ChannelKind::Position),
            channel(0, ChannelKind::Rotation),
            channel(1, ChannelKind::Rotation),
        ];
        let played = |root| rows.map(|row| row.is_played(root));
        assert_eq!(played(RootMotion::Still), [true, false, false, false, true]);
        assert_eq!(played(RootMotion::Travel), [true, true, true, false, true]);
        assert_eq!(played(RootMotion::Whole), [true; 5]);
    }

    #[test]
    fn a_line_has_the_keys_of_its_joint() {
        let turn = number(5, ChannelKind::Rotation, 1);
        let key = KeyPlace {
            track: turn,
            moment: Moment(4.0),
        };
        let rows = [KeyRow::All, joint(5), KeyRow::Number(turn), joint(2)];
        assert_eq!(rows.map(|row| row.has(&key)), [true, true, true, false]);
        let count = |row: KeyRow| {
            let animation = animation();
            row.tracks(&animation)
                .map(|(_, track)| track.keys.len())
                .sum::<usize>()
        };
        assert_eq!(rows.map(count), [2, 1, 1, 1]);
    }
}
