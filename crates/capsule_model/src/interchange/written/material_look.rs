use std::collections::BTreeMap;

use glam::Vec3;

use crate::exchange::{lit, roughness};
use crate::material::{
    BlendMode, ColourSource, Comparison, LayerTarget, Material, TextureCoordinates, TextureLayer,
};
use crate::mesh::FaceCulling;
use crate::model::Model;

/// What the modelling programs know of a material.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::interchange) struct MaterialLook<'a> {
    /// Its colour, as an amount of light.
    pub(in crate::interchange) colour: Vec3,
    /// Its opacity.
    pub(in crate::interchange) alpha: f32,
    /// How much it blurs what it reflects.
    pub(in crate::interchange) roughness: f32,
    /// The image that gives its colour.
    pub(in crate::interchange) layer: Option<&'a TextureLayer>,
    /// Whether what is behind is seen through it.
    pub(in crate::interchange) is_mixed: bool,
    /// The opacity under which nothing is seen, when it has holes.
    pub(in crate::interchange) holes: Option<f32>,
}

impl<'a> MaterialLook<'a> {
    /// What is written of a material.
    pub(in crate::interchange) fn new(material: &'a Material) -> Self {
        let mut layers = material.layers.iter();
        let is_mixed = material.blend != BlendMode::Opaque;
        let holes = match material.alpha_test.comparisons[0] {
            (Comparison::Greater | Comparison::GreaterOrEqual, limit) if limit > 0 => {
                Some(f32::from(limit) / f32::from(u8::MAX))
            }
            _ => None,
        };
        Self {
            colour: match material.colour_source {
                ColourSource::Vertex => Vec3::ONE,
                ColourSource::Material | ColourSource::Both => lit(material.diffuse),
            },
            alpha: material.alpha,
            roughness: roughness(material),
            layer: layers.find(|layer| {
                layer.coordinates == TextureCoordinates::Surface && layer.target == LayerTarget::Diffuse
            }),
            is_mixed,
            holes: holes.filter(|_| !is_mixed),
        }
    }
}

/// Whether each material is seen from both sides, which each surface says for itself.
pub(in crate::interchange) fn two_sided_materials(model: &Model) -> Vec<bool> {
    let mut sides = BTreeMap::new();
    for mesh in &model.meshes {
        *sides.entry(mesh.material).or_insert(false) |= mesh.culling == FaceCulling::None;
    }
    let materials = 0..model.materials.len();
    materials
        .map(|material| sides.get(&material).copied().unwrap_or_default())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::material::{AlphaTest, Join};

    #[test]
    fn a_material_that_is_seen_through_has_no_holes() {
        let holes = Material {
            alpha_test: AlphaTest {
                comparisons: [(Comparison::GreaterOrEqual, 51), (Comparison::Always, 0)],
                join: Join::And,
            },
            ..Material::default()
        };
        assert_eq!(MaterialLook::new(&holes).holes, Some(0.2));
        let mixed = Material {
            blend: BlendMode::Alpha,
            ..holes
        };
        let look = MaterialLook::new(&mixed);
        assert_eq!((look.is_mixed, look.holes), (true, None));
    }
}
