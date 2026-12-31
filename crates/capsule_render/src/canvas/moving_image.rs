use wgpu::{
    Extent3d, Origin3d, TexelCopyBufferLayout, TexelCopyTextureInfo, Texture, TextureAspect,
    TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureViewDescriptor,
};

use super::{CanvasRenderer, ImageResource};
use crate::device::GraphicsDevice;

const PIXEL_SIZE: u32 = 4;

/// An image whose pixels change all the time, such as the one of a film.
#[derive(Debug)]
pub struct MovingImage {
    texture: Texture,
    image: ImageResource,
}

impl MovingImage {
    /// A black image of `size` pixels.
    #[must_use]
    pub fn new(graphics: &GraphicsDevice, renderer: &CanvasRenderer, size: [u32; 2]) -> Self {
        let texture = graphics.device.create_texture(&TextureDescriptor {
            label: Some("moving image"),
            size: Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Rgba8Unorm,
            usage: TextureUsages::COPY_DST | TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = texture.create_view(&TextureViewDescriptor::default());
        Self {
            image: ImageResource::from_view(graphics, renderer, &view),
            texture,
        }
    }

    /// Width and height, in pixels.
    #[must_use]
    pub fn size(&self) -> [u32; 2] {
        [self.texture.width(), self.texture.height()]
    }

    /// Changes every pixel, given as red, green, blue and opacity from the upper left corner.
    ///
    /// What is drawn from now on shows the new pixels, even in commands that are already written.
    pub fn show(&self, graphics: &GraphicsDevice, pixels: &[u8]) {
        let destination = TexelCopyTextureInfo {
            texture: &self.texture,
            mip_level: 0,
            origin: Origin3d::ZERO,
            aspect: TextureAspect::All,
        };
        let layout = TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(self.texture.width() * PIXEL_SIZE),
            rows_per_image: None,
        };
        graphics
            .queue
            .write_texture(destination, pixels, layout, self.texture.size());
    }

    /// What it shows.
    #[must_use]
    pub const fn image(&self) -> &ImageResource {
        &self.image
    }
}
