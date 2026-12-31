use capsule_model::material::Material;
use tracing::warn;
use wgpu::{BindGroupDescriptor, BindGroupEntry, BindGroupLayout, BindingResource, Device};

use super::{MAXIMUM_LAYERS, SamplerSet, StoredMaterial, StoredPicture};
use crate::pipeline::{MATERIAL_UNIFORM_BINDING, sampler_binding, texture_binding};

/// Gives materials and their textures to the graphics card.
#[derive(Debug, Clone, Copy)]
pub(super) struct MaterialBinder<'a> {
    pub(super) device: &'a Device,
    pub(super) layout: &'a BindGroupLayout,
    pub(super) samplers: &'a SamplerSet,
    /// Picture of the layers a material does not have.
    pub(super) blank: &'a StoredPicture,
}

impl MaterialBinder<'_> {
    /// Binds a material, whose numbers are in `uniform`, to the pictures of its model.
    pub(super) fn bind(
        &self,
        material: &Material,
        uniform: BindingResource<'_>,
        pictures: &[StoredPicture],
    ) -> StoredMaterial {
        if material.layers.len() > MAXIMUM_LAYERS {
            warn!(
                count = material.layers.len(),
                "some textures of a material are not drawn"
            );
        }
        let mut entries = vec![BindGroupEntry {
            binding: MATERIAL_UNIFORM_BINDING,
            resource: uniform,
        }];
        for index in 0..MAXIMUM_LAYERS {
            let layer = material.layers.get(index);
            let picture = layer
                .and_then(|layer| pictures.get(layer.texture))
                .unwrap_or(self.blank);
            let wrap = layer.map(|layer| layer.wrap).unwrap_or_default();
            entries.push(BindGroupEntry {
                binding: texture_binding(index),
                resource: BindingResource::TextureView(&picture.view),
            });
            entries.push(BindGroupEntry {
                binding: sampler_binding(index),
                resource: BindingResource::Sampler(self.samplers.get(wrap)),
            });
        }
        let binding = self.device.create_bind_group(&BindGroupDescriptor {
            label: Some("material"),
            layout: self.layout,
            entries: &entries,
        });
        StoredMaterial::new(material, binding)
    }
}
