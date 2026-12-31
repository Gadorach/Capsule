use serde::{Deserialize, Serialize};

use super::{LayerProperty, MaterialAnimation};
use crate::animation::Track;
use crate::material::{Material, TexturePlacement};

/// What a movement changes of a material.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MaterialProperty {
    /// Its base colour.
    Diffuse,
    /// Its colour under ambient light.
    Ambient,
    /// The colour of its highlights.
    Specular,
    /// Its transparency, the opposite of its opacity.
    Transparency,
    /// Something of one of its textures.
    Layer {
        /// Position of the texture in the material.
        layer: usize,
        /// What it is.
        property: LayerProperty,
    },
}

impl MaterialProperty {
    /// What a material has without any texture.
    pub const OWN: [Self; 4] = [Self::Diffuse, Self::Ambient, Self::Specular, Self::Transparency];

    /// Everything a movement can change of a material that has some textures.
    pub fn all(layers: usize) -> impl Iterator<Item = Self> {
        let layers = (0..layers).flat_map(|layer| {
            LayerProperty::ALL
                .into_iter()
                .map(move |property| Self::Layer { layer, property })
        });
        Self::OWN.into_iter().chain(layers)
    }

    /// How many numbers it is made of.
    #[must_use]
    pub const fn count(self) -> usize {
        match self {
            Self::Diffuse | Self::Ambient | Self::Specular => 3,
            Self::Transparency => 1,
            Self::Layer { property, .. } => property.count(),
        }
    }

    /// Whether it is a colour.
    #[must_use]
    pub const fn is_colour(self) -> bool {
        match self {
            Self::Diffuse | Self::Ambient | Self::Specular => true,
            Self::Transparency => false,
            Self::Layer { property, .. } => property.is_colour(),
        }
    }

    /// Whether its values follow one another without anything between them, as images do.
    #[must_use]
    pub const fn has_steps(self) -> bool {
        matches!(
            self,
            Self::Layer {
                property: LayerProperty::Image,
                ..
            }
        )
    }

    /// Whether it is an angle.
    #[must_use]
    pub const fn is_angle(self) -> bool {
        matches!(
            self,
            Self::Layer {
                property: LayerProperty::Rotation,
                ..
            }
        )
    }

    /// The keys of its numbers, of which there are none for a texture that does not change.
    #[must_use]
    pub fn tracks(self, animation: &MaterialAnimation) -> &[Track] {
        match self {
            Self::Diffuse => &animation.diffuse.channels.axes,
            Self::Ambient => &animation.ambient.channels.axes,
            Self::Specular => &animation.specular.channels.axes,
            Self::Transparency => std::slice::from_ref(&animation.transparency),
            Self::Layer { layer, property } => {
                let mut layers = animation.layers.iter();
                let layer = layers.find(|animation| animation.layer == layer);
                layer.map_or(&[], |layer| property.tracks(layer))
            }
        }
    }

    /// The keys of its numbers, to change them.
    pub fn tracks_mut(self, animation: &mut MaterialAnimation) -> &mut [Track] {
        match self {
            Self::Diffuse => &mut animation.diffuse.channels.axes,
            Self::Ambient => &mut animation.ambient.channels.axes,
            Self::Specular => &mut animation.specular.channels.axes,
            Self::Transparency => std::slice::from_mut(&mut animation.transparency),
            Self::Layer { layer, property } => {
                let mut layers = animation.layers.iter_mut();
                let layer = layers.find(|animation| animation.layer == layer);
                layer.map_or(&mut [], |layer| property.tracks_mut(layer))
            }
        }
    }

    /// Its numbers in a material that does not change, those that it does not have being 0.
    ///
    /// `animation` is what changes the material, which tells how its textures are placed.
    #[must_use]
    pub fn at_rest(self, material: &Material, animation: &MaterialAnimation) -> [f32; 3] {
        match self {
            Self::Diffuse => material.diffuse.to_array(),
            Self::Ambient => material.ambient.to_array(),
            Self::Specular => material.specular.to_array(),
            Self::Transparency => [1.0 - material.alpha, 0.0, 0.0],
            Self::Layer { layer, property } => {
                let Some(texture) = material.layers.get(layer) else {
                    return [0.0; 3];
                };
                let mut layers = animation.layers.iter();
                let known = layers.find(|animation| animation.layer == layer);
                let placement = known.map_or_else(|| TexturePlacement::of_layer(texture), |known| known.rest);
                property.at_rest(texture, &placement)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use super::*;
    use crate::material::TextureLayer;
    use crate::scene::LayerAnimation;

    #[test]
    fn each_property_has_its_own_tracks() {
        let rest = TexturePlacement::default();
        let mut animation = MaterialAnimation {
            layers: vec![LayerAnimation::still(0, rest), LayerAnimation::still(1, rest)],
            ..MaterialAnimation::default()
        };
        let mut seen = std::collections::HashSet::new();
        for property in MaterialProperty::all(2) {
            let count = property.tracks(&animation).len();
            assert_eq!(count, property.count());
            assert_eq!(count == 3, property.is_colour());
            for track in property.tracks_mut(&mut animation) {
                assert!(seen.insert(std::ptr::from_ref(track)));
            }
        }
        let missing = MaterialProperty::Layer {
            layer: 2,
            property: LayerProperty::Constant,
        };
        assert!(missing.tracks(&animation).is_empty() && missing.tracks_mut(&mut animation).is_empty());
    }

    #[test]
    fn a_material_that_does_not_change_tells_its_numbers() {
        let material = Material {
            diffuse: Vec3::new(0.1, 0.2, 0.3),
            alpha: 0.75,
            layers: vec![TextureLayer::showing(4)],
            ..Material::default()
        };
        let still = MaterialAnimation::default();
        let numbers = |property: MaterialProperty| property.at_rest(&material, &still);
        let layer = |property| MaterialProperty::Layer { layer: 0, property };
        assert_eq!(numbers(MaterialProperty::Diffuse), [0.1, 0.2, 0.3]);
        assert_eq!(numbers(MaterialProperty::Transparency), [0.25, 0.0, 0.0]);
        assert_eq!(numbers(layer(LayerProperty::Image)), [4.0, 0.0, 0.0]);
        assert_eq!(numbers(layer(LayerProperty::Size)), [1.0, 1.0, 0.0]);
    }
}
