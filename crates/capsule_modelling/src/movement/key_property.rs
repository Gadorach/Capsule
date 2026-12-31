use capsule_model::animation::ChannelKind;
use capsule_model::scene::{MaterialProperty, PieceAnimation};

use super::track_edit::find_key;
use super::{KeyOwner, KeyPresence, KeyTrack};

/// Numbers of the space, which a joint has for each thing that a movement changes of it.
const AXES: usize = 3;

/// What keys that go together change: where a joint is, or a colour of a material.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum KeyProperty {
    /// Something of a joint.
    Joint {
        /// The joint, by its position in the part.
        joint: usize,
        /// What it is.
        kind: ChannelKind,
    },
    /// Something of a material.
    Material {
        /// The material, by its position in the model.
        material: usize,
        /// What it is.
        property: MaterialProperty,
    },
}

impl KeyProperty {
    /// What has it.
    #[must_use]
    pub const fn owner(self) -> KeyOwner {
        match self {
            Self::Joint { joint, .. } => KeyOwner::Joint(joint),
            Self::Material { material, .. } => KeyOwner::Material(material),
        }
    }

    /// The same thing of another owner, if this one can have it.
    #[must_use]
    pub const fn of(self, owner: KeyOwner) -> Option<Self> {
        match (self, owner) {
            (Self::Joint { kind, .. }, KeyOwner::Joint(joint)) => Some(Self::Joint { joint, kind }),
            (Self::Material { property, .. }, KeyOwner::Material(material)) => {
                Some(Self::Material { material, property })
            }
            (Self::Joint { .. }, KeyOwner::Material(_)) | (Self::Material { .. }, KeyOwner::Joint(_)) => None,
        }
    }

    /// What it is once a material has lost one of its textures, unless it was something of this one.
    #[must_use]
    pub(crate) const fn without_layer(self, material: usize, layer: usize) -> Option<Self> {
        match self {
            Self::Material {
                material: own,
                property:
                    MaterialProperty::Layer {
                        layer: place,
                        property,
                    },
            } if own == material && place >= layer => {
                if place == layer {
                    return None;
                }
                let layer = place - 1;
                let property = MaterialProperty::Layer { layer, property };
                Some(Self::Material { material, property })
            }
            Self::Material { .. } | Self::Joint { .. } => Some(self),
        }
    }

    /// The tracks of its numbers.
    pub fn tracks(self) -> impl Iterator<Item = KeyTrack> {
        let count = match self {
            Self::Joint { .. } => AXES,
            Self::Material { property, .. } => property.count(),
        };
        (0..count).map(move |axis| KeyTrack { property: self, axis })
    }

    /// Whether it has keys in a movement, and one at a frame.
    #[must_use]
    pub fn presence(self, animation: &PieceAnimation, frame: f32) -> KeyPresence {
        let tracks = || self.tracks().filter_map(|track| track.found_in(animation));
        if tracks().any(|track| find_key(track, frame).is_some()) {
            KeyPresence::Here
        } else if tracks().any(|track| !track.keys.is_empty()) {
            KeyPresence::Elsewhere
        } else {
            KeyPresence::None
        }
    }

    /// Whether its numbers have their keys together, as those of a colour do.
    #[must_use]
    pub const fn has_whole_keys(self) -> bool {
        matches!(self, Self::Material { .. })
    }

    /// Whether it is a colour.
    #[must_use]
    pub const fn is_colour(self) -> bool {
        match self {
            Self::Joint { .. } => false,
            Self::Material { property, .. } => property.is_colour(),
        }
    }

    /// Whether it is an angle.
    #[must_use]
    pub const fn is_angle(self) -> bool {
        match self {
            Self::Joint { kind, .. } => matches!(kind, ChannelKind::Rotation),
            Self::Material { property, .. } => property.is_angle(),
        }
    }

    /// Whether its values follow one another without anything between them, as images do.
    #[must_use]
    pub const fn has_steps(self) -> bool {
        match self {
            Self::Joint { .. } => false,
            Self::Material { property, .. } => property.has_steps(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::movement::testing::coloured;

    #[test]
    fn a_property_tells_where_its_keys_are() {
        let animation = coloured();
        let of = |property| KeyProperty::Material {
            material: 0,
            property,
        };
        let colour = of(MaterialProperty::Diffuse);
        assert_eq!(colour.presence(&animation, 5.0), KeyPresence::Here);
        assert_eq!(colour.presence(&animation, 6.0), KeyPresence::Elsewhere);
        let transparency = of(MaterialProperty::Transparency);
        assert_eq!(transparency.presence(&animation, 5.0), KeyPresence::None);
    }

    #[test]
    fn a_property_goes_to_another_owner_of_the_same_kind() {
        let colour = KeyProperty::Material {
            material: 2,
            property: MaterialProperty::Diffuse,
        };
        let place = KeyProperty::Joint {
            joint: 1,
            kind: ChannelKind::Position,
        };
        assert_eq!(colour.owner(), KeyOwner::Material(2));
        assert_eq!(
            colour.of(KeyOwner::Material(5)).map(KeyProperty::owner),
            Some(KeyOwner::Material(5))
        );
        assert_eq!(
            place.of(KeyOwner::Joint(3)).map(KeyProperty::owner),
            Some(KeyOwner::Joint(3))
        );
        assert_eq!(
            (colour.of(KeyOwner::Joint(2)), place.of(KeyOwner::Material(1))),
            (None, None)
        );
        assert_eq!([colour, place].map(|property| property.tracks().count()), [3, 3]);
    }
}
