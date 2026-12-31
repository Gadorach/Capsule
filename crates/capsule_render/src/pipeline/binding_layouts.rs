use wgpu::{
    BindGroupLayout, BindGroupLayoutDescriptor, BindGroupLayoutEntry, BindingType, BufferBindingType, Device,
    SamplerBindingType, ShaderStages, TextureSampleType, TextureViewDimension,
};

use crate::model::MAXIMUM_LAYERS;

pub(crate) const CAMERA_BINDING: u32 = 0;
pub(crate) const LIGHTING_BINDING: u32 = 1;
pub(crate) const JOINTS_BINDING: u32 = 2;
pub(crate) const INSTANCES_BINDING: u32 = 3;

pub(crate) const MATERIAL_UNIFORM_BINDING: u32 = 0;
const FIRST_TEXTURE_BINDING: u32 = 1;

/// Binding of the texture of a layer.
pub(crate) const fn texture_binding(layer: usize) -> u32 {
    FIRST_TEXTURE_BINDING + layer as u32
}

/// Binding of the sampler of a layer.
pub(crate) const fn sampler_binding(layer: usize) -> u32 {
    FIRST_TEXTURE_BINDING + (MAXIMUM_LAYERS + layer) as u32
}

/// What the shader reads, by how often it changes.
#[derive(Debug)]
pub(crate) struct BindingLayouts {
    /// Changes at every frame.
    pub(crate) frame: BindGroupLayout,
    /// Changes with the material.
    pub(crate) material: BindGroupLayout,
}

impl BindingLayouts {
    /// Declares the bindings.
    pub(crate) fn new(device: &Device) -> Self {
        let both = ShaderStages::VERTEX_FRAGMENT;
        let uniform = BufferBindingType::Uniform;
        let storage = BufferBindingType::Storage { read_only: true };
        let mut material = vec![buffer(MATERIAL_UNIFORM_BINDING, both, uniform)];
        for layer in 0..MAXIMUM_LAYERS {
            material.push(BindGroupLayoutEntry {
                binding: texture_binding(layer),
                visibility: ShaderStages::FRAGMENT,
                ty: BindingType::Texture {
                    sample_type: TextureSampleType::Float { filterable: true },
                    view_dimension: TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            });
            material.push(BindGroupLayoutEntry {
                binding: sampler_binding(layer),
                visibility: ShaderStages::FRAGMENT,
                ty: BindingType::Sampler(SamplerBindingType::Filtering),
                count: None,
            });
        }
        Self {
            frame: device.create_bind_group_layout(&BindGroupLayoutDescriptor {
                label: Some("frame"),
                entries: &[
                    buffer(CAMERA_BINDING, both, uniform),
                    buffer(LIGHTING_BINDING, ShaderStages::VERTEX, uniform),
                    buffer(JOINTS_BINDING, ShaderStages::VERTEX, storage),
                    buffer(INSTANCES_BINDING, ShaderStages::VERTEX, storage),
                ],
            }),
            material: device.create_bind_group_layout(&BindGroupLayoutDescriptor {
                label: Some("material"),
                entries: &material,
            }),
        }
    }
}

const fn buffer(binding: u32, visibility: ShaderStages, kind: BufferBindingType) -> BindGroupLayoutEntry {
    BindGroupLayoutEntry {
        binding,
        visibility,
        ty: BindingType::Buffer {
            ty: kind,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}
