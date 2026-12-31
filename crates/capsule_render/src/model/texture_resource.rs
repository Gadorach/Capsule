use std::iter;

use capsule_model::texture::TextureImage;
use wgpu::{
    Extent3d, Origin3d, TexelCopyBufferLayout, TexelCopyTextureInfo, Texture, TextureAspect,
    TextureDescriptor, TextureDimension, TextureFormat, TextureUsages,
};

use super::smaller_versions;
use crate::device::GraphicsDevice;
use crate::enlargement::ENLARGEMENT;

const BYTES_PER_PIXEL: u32 = 4;

/// Stores an image and its smaller versions in the graphics card.
pub(crate) fn store_texture(graphics: &GraphicsDevice, image: &TextureImage) -> Texture {
    store(graphics, image, 1)
}

/// Stores an image and its smaller versions after a larger one, which is left to be made.
pub(super) fn store_texture_with_room(graphics: &GraphicsDevice, image: &TextureImage) -> Texture {
    store(graphics, image, ENLARGEMENT)
}

fn store(graphics: &GraphicsDevice, image: &TextureImage, enlargement: u32) -> Texture {
    let smaller = smaller_versions(image);
    // Each version is twice as large as the next one.
    let first = enlargement.ilog2();
    let mut usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST;
    if first > 0 {
        usage |= TextureUsages::RENDER_ATTACHMENT;
    }
    let texture = graphics.device.create_texture(&TextureDescriptor {
        label: Some("model texture"),
        size: extent(image.width * enlargement, image.height * enlargement),
        mip_level_count: first + 1 + smaller.len() as u32,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: TextureFormat::Rgba8Unorm,
        usage,
        view_formats: &[],
    });
    for (level, version) in (first..).zip(iter::once(image).chain(&smaller)) {
        graphics.queue.write_texture(
            TexelCopyTextureInfo {
                texture: &texture,
                mip_level: level,
                origin: Origin3d::ZERO,
                aspect: TextureAspect::All,
            },
            &version.pixels,
            TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(version.width * BYTES_PER_PIXEL),
                rows_per_image: None,
            },
            extent(version.width, version.height),
        );
    }
    texture
}

const fn extent(width: u32, height: u32) -> Extent3d {
    Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    }
}
