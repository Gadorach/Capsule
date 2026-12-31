use capsule_model::texture::TextureImage;
use wgpu::{
    BindGroup, BindGroupDescriptor, BindGroupEntry, BindingResource, TextureView, TextureViewDescriptor,
};

use super::CanvasRenderer;
use super::canvas_renderer::{SAMPLER_BINDING, TEXTURE_BINDING};
use crate::device::GraphicsDevice;
use crate::model::store_texture;

/// An image stored in the graphics card.
#[derive(Debug)]
pub struct ImageResource {
    pub(super) binding: BindGroup,
}

impl ImageResource {
    /// Stores an image.
    #[must_use]
    pub fn new(graphics: &GraphicsDevice, renderer: &CanvasRenderer, image: &TextureImage) -> Self {
        let texture = store_texture(graphics, image);
        Self::from_view(
            graphics,
            renderer,
            &texture.create_view(&TextureViewDescriptor::default()),
        )
    }

    /// An image that is already in the graphics card.
    pub(super) fn from_view(
        graphics: &GraphicsDevice,
        renderer: &CanvasRenderer,
        view: &TextureView,
    ) -> Self {
        Self {
            binding: graphics.device.create_bind_group(&BindGroupDescriptor {
                label: Some("canvas image"),
                layout: renderer.image_layout(),
                entries: &[
                    BindGroupEntry {
                        binding: TEXTURE_BINDING,
                        resource: BindingResource::TextureView(view),
                    },
                    BindGroupEntry {
                        binding: SAMPLER_BINDING,
                        resource: BindingResource::Sampler(renderer.sampler()),
                    },
                ],
            }),
        }
    }
}
