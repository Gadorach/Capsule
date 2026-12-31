use glam::{FloatExt, Vec3};

use super::{AlphaTest, BlendMode, ColourSource, DepthTest, DrawTurn, TextureLayer};
use crate::mesh::FaceCulling;

/// The look of a surface.
#[derive(Debug, Clone, PartialEq)]
pub struct Material {
    /// Base colour.
    pub diffuse: Vec3,
    /// Colour under ambient light.
    pub ambient: Vec3,
    /// Highlight colour.
    pub specular: Vec3,
    /// Opacity, from 0 to 1.
    pub alpha: f32,
    /// Sharpness of the highlight.
    pub shininess: f32,
    /// Origin of the base colour.
    pub colour_source: ColourSource,
    /// Origin of the opacity.
    pub alpha_source: ColourSource,
    /// Whether lights affect the surface.
    pub is_lit: bool,
    /// Whether the surface has highlights.
    pub has_specular: bool,
    /// How the surface mixes with what is behind it.
    pub blend: BlendMode,
    /// When the surface is drawn, whether it mixes with what is behind it or not.
    pub turn: DrawTurn,
    /// Condition a pixel must meet to be drawn.
    pub alpha_test: AlphaTest,
    /// Where it has to be, from what is already drawn, to be drawn.
    pub depth_test: DepthTest,
    /// Whether the surface hides what is drawn behind it later.
    pub writes_depth: bool,
    /// Side left out, whatever the meshes say.
    pub culling: Option<FaceCulling>,
    /// Textures, in the order they are applied.
    pub layers: Vec<TextureLayer>,
}

impl Default for Material {
    /// A white surface that lights affect, without any image.
    fn default() -> Self {
        Self {
            diffuse: Vec3::ONE,
            ambient: Vec3::ONE,
            specular: Vec3::ZERO,
            alpha: 1.0,
            shininess: 1.0,
            colour_source: ColourSource::Material,
            alpha_source: ColourSource::Material,
            is_lit: true,
            has_specular: false,
            blend: BlendMode::Opaque,
            turn: DrawTurn::First,
            alpha_test: AlphaTest::default(),
            depth_test: DepthTest::default(),
            writes_depth: true,
            culling: None,
            layers: Vec::new(),
        }
    }
}

impl Material {
    /// The surface when what is behind it is seen through it.
    #[must_use]
    pub fn seen_through(&self, opacity: f32) -> Self {
        Self {
            alpha: opacity,
            colour_source: ColourSource::Material,
            alpha_source: ColourSource::Material,
            has_specular: false,
            blend: match self.blend {
                BlendMode::Opaque => BlendMode::Alpha,
                blend => blend,
            },
            turn: DrawTurn::Last,
            writes_depth: false,
            ..self.clone()
        }
    }

    /// The shape of the surface alone, in black.
    #[must_use]
    pub fn silhouette(&self, opacity: f32) -> Self {
        Self {
            diffuse: Vec3::ZERO,
            ambient: Vec3::ZERO,
            layers: Vec::new(),
            ..self.seen_through(opacity)
        }
    }

    /// The surface when its first layer shows the only picture of its model, and has no other layer.
    #[must_use]
    pub fn with_only_picture(&self) -> Self {
        let first = self.layers.first();
        let layers = first.map(|layer| TextureLayer {
            texture: 0,
            ..layer.clone()
        });
        Self {
            layers: layers.into_iter().collect(),
            ..self.clone()
        }
    }

    /// The look between this one and the next one, `share` going from 0 to 1.
    ///
    /// What has nothing in between is as in the next one.
    #[must_use]
    pub fn towards(&self, next: &Self, share: f32) -> Self {
        let has_same_layers = self.layers.len() == next.layers.len();
        let layers = if has_same_layers {
            let layers = self.layers.iter().zip(&next.layers);
            layers.map(|(layer, next)| layer.towards(next, share)).collect()
        } else {
            next.layers.clone()
        };
        Self {
            diffuse: self.diffuse.lerp(next.diffuse, share),
            ambient: self.ambient.lerp(next.ambient, share),
            specular: self.specular.lerp(next.specular, share),
            alpha: self.alpha.lerp(next.alpha, share),
            layers,
            ..*next
        }
    }
}

#[cfg(test)]
mod tests {
    use glam::Affine2;

    use super::*;
    use crate::material::{AlphaCombine, ColourCombine, LayerTarget, TextureCoordinates};
    use crate::texture::TextureWrap;

    fn surface(blend: BlendMode) -> Material {
        Material {
            diffuse: Vec3::ONE,
            ambient: Vec3::ONE,
            specular: Vec3::ONE,
            alpha: 1.0,
            shininess: 10.0,
            colour_source: ColourSource::Vertex,
            alpha_source: ColourSource::Vertex,
            is_lit: true,
            has_specular: true,
            blend,
            turn: DrawTurn::First,
            alpha_test: AlphaTest::default(),
            depth_test: DepthTest::default(),
            writes_depth: true,
            culling: None,
            layers: vec![TextureLayer {
                texture: 0,
                coordinates: TextureCoordinates::Surface,
                placement: Affine2::IDENTITY,
                wrap: [TextureWrap::Clamp; 2],
                target: LayerTarget::Diffuse,
                colour: ColourCombine::Replace,
                alpha: AlphaCombine::Keep,
                amount: 1.0,
                recolouring: None,
            }],
        }
    }

    #[test]
    fn what_is_behind_is_seen_through_a_surface() {
        let seen = surface(BlendMode::Opaque).seen_through(0.4);
        assert_eq!((seen.alpha, seen.blend), (0.4, BlendMode::Alpha));
        assert_eq!(seen.alpha_source, ColourSource::Material);
        assert!(!seen.writes_depth && seen.turn == DrawTurn::Last);
        assert_eq!(seen.layers.len(), 1);
        let bright = surface(BlendMode::Additive).seen_through(0.4);
        assert_eq!(bright.blend, BlendMode::Additive);
    }

    #[test]
    fn a_silhouette_is_black_and_has_no_picture() {
        let shape = surface(BlendMode::Opaque).silhouette(0.5);
        assert_eq!((shape.diffuse, shape.ambient), (Vec3::ZERO, Vec3::ZERO));
        assert_eq!((shape.alpha, shape.layers.len()), (0.5, 0));
    }
}
