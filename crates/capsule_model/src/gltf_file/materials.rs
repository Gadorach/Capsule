use glam::{Affine2, Vec2, Vec3};
use gltf::Material;
use gltf::material::AlphaMode;
use gltf::texture::{Info, WrappingMode};

use super::GltfReader;
use crate::exchange::{ExchangeLayer, ExchangeMaterial, Transparency, displayed};
use crate::texture::TextureWrap;

/// Opacity under which a surface has holes, when the file does not say it.
const USUAL_LIMIT: f32 = 0.5;

impl GltfReader {
    pub(super) fn materials(&self) -> Vec<ExchangeMaterial> {
        self.document
            .materials()
            .map(|source| material(&source))
            .collect()
    }
}

/// The set of texture coordinates a material uses.
pub(super) fn coordinate_set(material: &Material) -> u32 {
    let texture = material.pbr_metallic_roughness().base_color_texture();
    texture.map_or(0, |texture| {
        let placement = texture.texture_transform();
        placement
            .and_then(|placement| placement.tex_coord())
            .unwrap_or(texture.tex_coord())
    })
}

fn material(source: &Material) -> ExchangeMaterial {
    let surface = source.pbr_metallic_roughness();
    let [red, green, blue, alpha] = surface.base_color_factor();
    ExchangeMaterial {
        name: source.name().map(str::to_owned),
        colour: displayed(Vec3::new(red, green, blue)),
        alpha,
        roughness: surface.roughness_factor(),
        transparency: match source.alpha_mode() {
            AlphaMode::Opaque => Transparency::Opaque,
            AlphaMode::Mask => Transparency::Holes(source.alpha_cutoff().unwrap_or(USUAL_LIMIT)),
            AlphaMode::Blend => Transparency::Mixed,
        },
        is_two_sided: source.double_sided(),
        is_lit: !source.unlit(),
        layer: surface.base_color_texture().map(|texture| layer(&texture)),
    }
}

fn layer(texture: &Info) -> ExchangeLayer {
    let sampler = texture.texture().sampler();
    let placement = texture.texture_transform().map(|placement| {
        // The coordinates go down, which makes the turns go the other way.
        Affine2::from_scale_angle_translation(
            Vec2::from(placement.scale()),
            -placement.rotation(),
            Vec2::from(placement.offset()),
        )
    });
    ExchangeLayer {
        picture: texture.texture().source().index(),
        wrap: [sampler.wrap_s(), sampler.wrap_t()].map(|wrap| match wrap {
            WrappingMode::ClampToEdge => TextureWrap::Clamp,
            WrappingMode::MirroredRepeat => TextureWrap::Mirror,
            WrappingMode::Repeat => TextureWrap::Repeat,
        }),
        placement: placement.unwrap_or_default(),
    }
}
