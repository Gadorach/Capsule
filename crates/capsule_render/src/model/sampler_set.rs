use std::collections::HashMap;

use capsule_model::texture::TextureWrap;
use wgpu::{AddressMode, FilterMode, MipmapFilterMode, Sampler, SamplerDescriptor};

use crate::device::GraphicsDevice;

const WRAPS: [TextureWrap; 3] = [TextureWrap::Clamp, TextureWrap::Repeat, TextureWrap::Mirror];
/// Samples taken along a surface seen at a low angle.
const ANISOTROPY: u16 = 8;

/// Ways to read a texture, by its behaviour outside its edges.
#[derive(Debug)]
pub(super) struct SamplerSet {
    samplers: HashMap<[TextureWrap; 2], Sampler>,
    fallback: Sampler,
}

impl SamplerSet {
    /// Creates every way.
    pub(super) fn new(graphics: &GraphicsDevice) -> Self {
        let sampler = |[horizontal, vertical]: [TextureWrap; 2]| {
            graphics.device.create_sampler(&SamplerDescriptor {
                label: Some("model texture"),
                address_mode_u: address_mode(horizontal),
                address_mode_v: address_mode(vertical),
                mag_filter: FilterMode::Linear,
                min_filter: FilterMode::Linear,
                mipmap_filter: MipmapFilterMode::Linear,
                anisotropy_clamp: ANISOTROPY,
                ..SamplerDescriptor::default()
            })
        };
        let wraps = WRAPS
            .iter()
            .flat_map(|&horizontal| WRAPS.map(|vertical| [horizontal, vertical]));
        Self {
            samplers: wraps.map(|wrap| (wrap, sampler(wrap))).collect(),
            fallback: sampler([TextureWrap::default(); 2]),
        }
    }

    /// The way to read a texture.
    pub(super) fn get(&self, wrap: [TextureWrap; 2]) -> &Sampler {
        self.samplers.get(&wrap).unwrap_or(&self.fallback)
    }
}

const fn address_mode(wrap: TextureWrap) -> AddressMode {
    match wrap {
        TextureWrap::Clamp => AddressMode::ClampToEdge,
        TextureWrap::Repeat => AddressMode::Repeat,
        TextureWrap::Mirror => AddressMode::MirrorRepeat,
    }
}
