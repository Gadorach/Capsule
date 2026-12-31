use serde::{Deserialize, Serialize};

use super::LayerAnimation;
use crate::animation::Track;
use crate::material::{TextureLayer, TexturePlacement};

/// What a movement changes of a texture of a material.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LayerProperty {
    /// The image it shows.
    Image,
    /// Its move, across and down.
    Position,
    /// Its size, across and down.
    Size,
    /// Its turn.
    Rotation,
    /// The amount used by the blending operations.
    Amount,
    /// The constant of its colour equation.
    Constant,
    /// The first register of its colour equation.
    FirstRegister,
    /// The second register of its colour equation.
    SecondRegister,
}

impl LayerProperty {
    /// Everything a movement can change.
    pub const ALL: [Self; 8] = [
        Self::Image,
        Self::Position,
        Self::Size,
        Self::Rotation,
        Self::Amount,
        Self::Constant,
        Self::FirstRegister,
        Self::SecondRegister,
    ];

    /// Whether it is a colour.
    #[must_use]
    pub const fn is_colour(self) -> bool {
        matches!(self, Self::Constant | Self::FirstRegister | Self::SecondRegister)
    }

    /// How many numbers it is made of.
    #[must_use]
    pub const fn count(self) -> usize {
        match self {
            Self::Image | Self::Rotation | Self::Amount => 1,
            Self::Position | Self::Size => 2,
            Self::Constant | Self::FirstRegister | Self::SecondRegister => 3,
        }
    }

    /// The keys of its numbers.
    #[must_use]
    pub const fn tracks(self, layer: &LayerAnimation) -> &[Track] {
        let [first, second] = &layer.registers;
        match self {
            Self::Image => std::slice::from_ref(&layer.image),
            Self::Position => &layer.translation,
            Self::Size => &layer.scale,
            Self::Rotation => std::slice::from_ref(&layer.rotation),
            Self::Amount => std::slice::from_ref(&layer.amount),
            Self::Constant => &layer.constant.channels.axes,
            Self::FirstRegister => &first.channels.axes,
            Self::SecondRegister => &second.channels.axes,
        }
    }

    /// The keys of its numbers, to change them.
    pub const fn tracks_mut(self, layer: &mut LayerAnimation) -> &mut [Track] {
        let [first, second] = &mut layer.registers;
        match self {
            Self::Image => std::slice::from_mut(&mut layer.image),
            Self::Position => &mut layer.translation,
            Self::Size => &mut layer.scale,
            Self::Rotation => std::slice::from_mut(&mut layer.rotation),
            Self::Amount => std::slice::from_mut(&mut layer.amount),
            Self::Constant => &mut layer.constant.channels.axes,
            Self::FirstRegister => &mut first.channels.axes,
            Self::SecondRegister => &mut second.channels.axes,
        }
    }

    /// Its numbers in a texture that does not change, those that it does not have being 0.
    ///
    /// `placement` is how the texture is placed.
    pub(super) fn at_rest(self, layer: &TextureLayer, placement: &TexturePlacement) -> [f32; 3] {
        let colours = layer
            .recolouring
            .map(|recolouring| (recolouring.constant, recolouring.registers));
        let (constant, [first, second]) = colours.unwrap_or_default();
        match self {
            Self::Image => [layer.texture as f32, 0.0, 0.0],
            Self::Position => placement.translation.extend(0.0).to_array(),
            Self::Size => placement.scale.extend(0.0).to_array(),
            Self::Rotation => [placement.rotation, 0.0, 0.0],
            Self::Amount => [layer.amount, 0.0, 0.0],
            Self::Constant => constant.to_array(),
            Self::FirstRegister => first.to_array(),
            Self::SecondRegister => second.to_array(),
        }
    }
}
