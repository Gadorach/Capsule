use wgpu::{
    Extent3d, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureView,
    TextureViewDescriptor,
};

use super::{CanvasRenderer, ImageResource};
use crate::device::GraphicsDevice;
use crate::renderer::DrawTarget;

/// An image the graphics card draws on before it shows it.
#[derive(Debug)]
pub struct DrawnImage {
    view: TextureView,
    size: [u32; 2],
    image: ImageResource,
}

impl DrawnImage {
    /// An image of `size` pixels.
    #[must_use]
    pub fn new(
        graphics: &GraphicsDevice,
        renderer: &CanvasRenderer,
        format: TextureFormat,
        size: [u32; 2],
    ) -> Self {
        let texture = graphics.device.create_texture(&TextureDescriptor {
            label: Some("drawn image"),
            size: Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = texture.create_view(&TextureViewDescriptor::default());
        Self {
            image: ImageResource::from_view(graphics, renderer, &view),
            view,
            size,
        }
    }

    /// Width and height, in pixels.
    #[must_use]
    pub const fn size(&self) -> [u32; 2] {
        self.size
    }

    /// What to draw on.
    #[must_use]
    pub const fn target(&self) -> DrawTarget<'_> {
        DrawTarget::new(&self.view, self.size)
    }

    /// What it shows.
    #[must_use]
    pub const fn image(&self) -> &ImageResource {
        &self.image
    }
}
