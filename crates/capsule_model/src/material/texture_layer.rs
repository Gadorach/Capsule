use glam::{Affine2, FloatExt};
use serde::{Deserialize, Serialize};

use super::{AlphaCombine, ColourCombine, LayerTarget, Recolouring, TextureCoordinates};
use crate::texture::TextureWrap;

/// Longest move of a texture in one tick, as a share of it, that is a slide and not another part of the texture.
const LONGEST_SLIDE: f32 = 0.03;

/// One texture applied to a surface.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TextureLayer {
    /// Position of the image in the model's textures.
    pub texture: usize,
    /// How the texture is laid on the surface.
    pub coordinates: TextureCoordinates,
    /// Placement applied to the coordinates before sampling.
    pub placement: Affine2,
    /// Behaviour outside the texture, horizontally and vertically.
    pub wrap: [TextureWrap; 2],
    /// Part of the surface the layer changes.
    pub target: LayerTarget,
    /// How the colours join.
    pub colour: ColourCombine,
    /// How the alphas join.
    pub alpha: AlphaCombine,
    /// Amount used by the blending operations.
    pub amount: f32,
    /// Change of the texture's colours before they join.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recolouring: Option<Recolouring>,
}

impl TextureLayer {
    /// An image that is laid as the surface says, and that the colour of the surface multiplies.
    #[must_use]
    pub const fn showing(texture: usize) -> Self {
        Self {
            texture,
            coordinates: TextureCoordinates::Surface,
            placement: Affine2::IDENTITY,
            wrap: [TextureWrap::Repeat; 2],
            target: LayerTarget::Diffuse,
            colour: ColourCombine::Multiply,
            alpha: AlphaCombine::Multiply,
            amount: 1.0,
            recolouring: None,
        }
    }

    /// The layer between this one and the next one, `share` going from 0 to 1.
    pub(super) fn towards(&self, next: &Self, share: f32) -> Self {
        let slides = self.placement.abs_diff_eq(next.placement, LONGEST_SLIDE);
        if self.texture != next.texture || !slides {
            return next.clone();
        }
        let (from, to) = (self.placement, next.placement);
        Self {
            placement: Affine2::from_mat2_translation(
                from.matrix2 * (1.0 - share) + to.matrix2 * share,
                from.translation.lerp(to.translation, share),
            ),
            amount: self.amount.lerp(next.amount, share),
            ..next.clone()
        }
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec2;

    use super::*;

    fn layer(texture: usize, place: f32) -> TextureLayer {
        TextureLayer {
            texture,
            coordinates: TextureCoordinates::Surface,
            placement: Affine2::from_translation(Vec2::X * place),
            wrap: [TextureWrap::Repeat; 2],
            target: LayerTarget::Diffuse,
            colour: ColourCombine::default(),
            alpha: AlphaCombine::default(),
            amount: place,
            recolouring: None,
        }
    }

    #[test]
    fn a_texture_slides_but_never_through_another_picture() {
        let from = layer(0, 0.0);
        assert_eq!(from.towards(&layer(0, 0.02), 0.5), layer(0, 0.01));
        assert_eq!(from.towards(&layer(0, 0.25), 0.5), layer(0, 0.25));
        assert_eq!(from.towards(&layer(1, 0.02), 0.5), layer(1, 0.02));
    }
}
