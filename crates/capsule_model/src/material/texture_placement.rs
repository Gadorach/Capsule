use glam::{Affine2, Mat2, Vec2};

use super::TextureLayer;
use crate::texture::TextureWrap;

/// How a texture is moved, turned and sized on a surface.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TexturePlacement {
    /// Move, as a share of the texture.
    pub translation: Vec2,
    /// Size of the texture on the surface.
    pub scale: Vec2,
    /// Turn, in radians.
    pub rotation: f32,
    /// Copies of the texture in its size, across and down.
    pub repeat: Vec2,
    /// Whether the texture is mirrored every other time downwards.
    pub is_mirrored_down: bool,
}

impl Default for TexturePlacement {
    /// The texture as the surface lays it.
    fn default() -> Self {
        Self::of(&Affine2::IDENTITY, false)
    }
}

impl TexturePlacement {
    /// The placement that changes the coordinates as `affine` does, in a texture that is mirrored downwards or not.
    ///
    /// A change that turns the coordinates once they have been sized differently across and down has none: the turn of
    /// its first row is kept.
    pub(crate) fn of(affine: &Affine2, is_mirrored_down: bool) -> Self {
        let across = affine.matrix2.row(0);
        let down = affine.matrix2.row(1);
        let rotation = if across == Vec2::ZERO {
            libm::atan2f(-down.x, down.y)
        } else {
            libm::atan2f(across.y, across.x)
        };
        let turn = Mat2::from_angle(rotation);
        let factors = Vec2::new(across.dot(turn.x_axis), down.dot(turn.y_axis));
        let is_flat = factors.cmpeq(Vec2::ZERO);
        let scale = Vec2::select(is_flat, Vec2::ZERO, factors.recip());
        let mut translation = -(turn * (affine.translation * scale));
        if is_mirrored_down {
            translation.y -= scale.y;
        }
        Self {
            translation,
            scale,
            rotation,
            repeat: Vec2::ONE,
            is_mirrored_down,
        }
    }

    /// How the texture of a layer is placed.
    pub(crate) fn of_layer(layer: &TextureLayer) -> Self {
        let [_, down] = layer.wrap;
        Self::of(&layer.placement, down == TextureWrap::Mirror)
    }

    /// The same change of the coordinates with other copies of the texture in its size.
    pub(crate) fn repeated(self, repeat: Vec2) -> Self {
        Self {
            scale: self.scale * repeat / self.repeat,
            repeat,
            ..self
        }
    }

    /// The change of the coordinates of the surface before the texture is read.
    ///
    /// The console moves the coordinates first, then turns them, then scales them.
    #[must_use]
    pub fn affine(&self) -> Affine2 {
        let is_flat = self.scale.abs().cmplt(Vec2::splat(f32::EPSILON));
        let scale = Vec2::select(is_flat, Vec2::ZERO, self.repeat / self.scale);
        let mut translation = -self.translation;
        if self.is_mirrored_down && scale.y != 0.0 {
            translation.y -= scale.y.recip();
        }
        let turn = Mat2::from_angle(-self.rotation);
        Affine2::from_mat2(Mat2::from_diagonal(scale) * turn) * Affine2::from_translation(translation)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLACEMENT: TexturePlacement = TexturePlacement {
        translation: Vec2::ZERO,
        scale: Vec2::ONE,
        rotation: 0.0,
        repeat: Vec2::ONE,
        is_mirrored_down: false,
    };

    #[test]
    fn a_texture_moves_against_the_coordinates() {
        let placement = TexturePlacement {
            translation: Vec2::new(0.25, 0.0),
            repeat: Vec2::new(2.0, 1.0),
            ..PLACEMENT
        };
        assert_eq!(
            placement.affine().transform_point2(Vec2::ONE),
            Vec2::new(1.5, 1.0)
        );
    }

    #[test]
    fn a_change_of_the_coordinates_has_its_placement() {
        let changes = [
            TexturePlacement {
                translation: Vec2::new(0.25, -0.5),
                scale: Vec2::new(0.5, 2.0),
                rotation: 0.7,
                is_mirrored_down: true,
                ..PLACEMENT
            },
            TexturePlacement {
                translation: Vec2::new(3.0, 0.5),
                scale: Vec2::new(-1.0, 0.25),
                rotation: -2.5,
                ..PLACEMENT
            },
            TexturePlacement {
                translation: Vec2::new(0.0, 0.5),
                scale: Vec2::new(0.0, 0.25),
                rotation: 0.3,
                ..PLACEMENT
            },
        ];
        for placement in changes {
            let affine = placement.affine();
            let again = TexturePlacement::of(&affine, placement.is_mirrored_down).affine();
            assert!(again.abs_diff_eq(affine, 1e-5), "{again} instead of {affine}");
        }
        assert_eq!(TexturePlacement::default(), PLACEMENT);
    }

    #[test]
    fn a_texture_with_other_copies_in_its_size_stays_where_it_is() {
        let placement = TexturePlacement {
            translation: Vec2::new(0.25, -0.5),
            scale: Vec2::new(0.5, 2.0),
            is_mirrored_down: true,
            ..PLACEMENT
        };
        let repeated = placement.repeated(Vec2::new(2.0, 4.0));
        assert_eq!(repeated.scale, Vec2::new(1.0, 8.0));
        assert_eq!(repeated.affine(), placement.affine());
        assert_eq!(repeated.repeated(Vec2::ONE), placement);
    }

    #[test]
    fn a_texture_without_size_shows_one_place() {
        let placement = TexturePlacement {
            scale: Vec2::ZERO,
            ..PLACEMENT
        };
        assert_eq!(placement.affine().transform_point2(Vec2::ONE), Vec2::ZERO);
    }
}
