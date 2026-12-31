use glam::Vec3;

use super::{ExchangeLayer, Transparency};
use crate::material::{
    AlphaCombine, AlphaTest, BlendMode, ColourCombine, ColourSource, Comparison, DepthTest, DrawTurn, Join,
    LayerTarget, Material, TextureCoordinates, TextureLayer,
};
use crate::mesh::FaceCulling;

/// Rougher surfaces have no highlight.
const ROUGHEST_SHINE: f32 = 0.6;
const SHARPEST_SHINE: f32 = 128.0;
const ROUGHEST: f32 = 1.0;

/// The look of a surface.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ExchangeMaterial {
    /// Its name, if it has any.
    pub(crate) name: Option<String>,
    /// Colour, as a screen shows it.
    pub(crate) colour: Vec3,
    /// Opacity, from 0 to 1.
    pub(crate) alpha: f32,
    /// How much it blurs what it reflects, from 0 to 1.
    pub(crate) roughness: f32,
    /// What the opacity does.
    pub(crate) transparency: Transparency,
    /// Whether it is seen from behind.
    pub(crate) is_two_sided: bool,
    /// Whether lights affect it.
    pub(crate) is_lit: bool,
    /// What is on it.
    pub(crate) layer: Option<ExchangeLayer>,
}

impl Default for ExchangeMaterial {
    fn default() -> Self {
        Self {
            name: None,
            colour: Vec3::ONE,
            alpha: 1.0,
            roughness: ROUGHEST,
            transparency: Transparency::Opaque,
            is_two_sided: false,
            is_lit: true,
            layer: None,
        }
    }
}

impl ExchangeMaterial {
    /// Side its surfaces are not seen from.
    pub(super) const fn culling(&self) -> FaceCulling {
        if self.is_two_sided {
            FaceCulling::None
        } else {
            FaceCulling::Back
        }
    }

    /// The material the engine uses, on surfaces that have the colours of their corners or not.
    pub(super) fn material(&self, is_coloured: bool) -> Material {
        let shine = (1.0 - self.roughness / ROUGHEST_SHINE).max(0.0);
        let is_mixed = self.transparency == Transparency::Mixed;
        let colours = if is_coloured {
            ColourSource::Both
        } else {
            ColourSource::Material
        };
        let layer = self.layer.map(|layer| TextureLayer {
            texture: layer.picture,
            coordinates: TextureCoordinates::Surface,
            placement: layer.placement,
            wrap: layer.wrap,
            target: LayerTarget::Diffuse,
            colour: ColourCombine::Multiply,
            alpha: AlphaCombine::Multiply,
            amount: 1.0,
            recolouring: None,
        });
        Material {
            diffuse: self.colour,
            ambient: self.colour,
            specular: Vec3::splat(shine),
            alpha: self.alpha,
            shininess: (SHARPEST_SHINE * shine).max(1.0),
            colour_source: colours,
            alpha_source: if self.transparency == Transparency::Opaque {
                ColourSource::Material
            } else {
                colours
            },
            is_lit: self.is_lit,
            has_specular: shine > 0.0,
            blend: if is_mixed {
                BlendMode::Alpha
            } else {
                BlendMode::Opaque
            },
            alpha_test: match self.transparency {
                Transparency::Holes(limit) => AlphaTest {
                    comparisons: [
                        (Comparison::GreaterOrEqual, (limit * f32::from(u8::MAX)) as u8),
                        (Comparison::Always, 0),
                    ],
                    join: Join::And,
                },
                Transparency::Opaque | Transparency::Mixed => AlphaTest::default(),
            },
            turn: if is_mixed { DrawTurn::Last } else { DrawTurn::First },
            depth_test: DepthTest::default(),
            writes_depth: !is_mixed,
            culling: None,
            layers: layer.into_iter().collect(),
        }
    }
}

/// How much a material blurs what it reflects, so that a modelling program shows its highlights.
pub(crate) fn roughness(material: &Material) -> f32 {
    if !material.has_specular {
        return ROUGHEST;
    }
    let shine = (material.shininess / SHARPEST_SHINE).clamp(0.0, 1.0);
    ROUGHEST_SHINE * (1.0 - shine)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_smooth_surface_shines_and_a_rough_one_does_not() {
        let look = |roughness| {
            ExchangeMaterial {
                roughness,
                ..ExchangeMaterial::default()
            }
            .material(false)
        };
        assert!(look(0.1).shininess > look(0.4).shininess);
        assert!(!look(ROUGHEST).has_specular);
        assert!((roughness(&look(0.3)) - 0.3).abs() < 1e-5);
        assert_eq!(roughness(&look(ROUGHEST)), ROUGHEST);
    }

    #[test]
    fn the_opacity_does_what_the_material_says() {
        let look = |transparency| {
            ExchangeMaterial {
                transparency,
                ..ExchangeMaterial::default()
            }
            .material(true)
        };
        let mixed = look(Transparency::Mixed);
        assert_eq!((mixed.blend, mixed.writes_depth), (BlendMode::Alpha, false));
        let holes = look(Transparency::Holes(0.5));
        assert_eq!(holes.alpha_test.comparisons[0], (Comparison::GreaterOrEqual, 127));
        assert_eq!(look(Transparency::Opaque).alpha_source, ColourSource::Material);
    }
}
