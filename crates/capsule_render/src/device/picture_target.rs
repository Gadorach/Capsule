use wgpu::{
    BufferDescriptor, BufferUsages, COPY_BYTES_PER_ROW_ALIGNMENT, CommandEncoderDescriptor, Extent3d,
    MapMode, TexelCopyBufferInfo, TexelCopyBufferLayout, Texture, TextureDescriptor, TextureDimension,
    TextureFormat, TextureUsages, TextureView, TextureViewDescriptor,
};

use super::{GraphicsDevice, GraphicsError};

const BYTES_PER_PIXEL: u32 = 4;

/// A picture to draw on, which can be read back.
#[derive(Debug)]
pub struct PictureTarget {
    texture: Texture,
}

/// A picture read back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    /// Width and height, in pixels.
    pub size: [u32; 2],
    /// Rows from top to bottom, four bytes per pixel: red, green, blue, alpha.
    pub pixels: Vec<u8>,
}

#[cfg(test)]
impl From<Texture> for PictureTarget {
    /// The picture of a texture of the same format, which can be copied.
    fn from(texture: Texture) -> Self {
        Self { texture }
    }
}

impl PictureTarget {
    /// Format of the pixels.
    pub const FORMAT: TextureFormat = TextureFormat::Rgba8Unorm;

    /// An empty picture.
    #[must_use]
    pub fn new(graphics: &GraphicsDevice, size: [u32; 2]) -> Self {
        let [width, height] = size.map(|length| length.max(1));
        let texture = graphics.device.create_texture(&TextureDescriptor {
            label: Some("picture"),
            size: Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: Self::FORMAT,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        Self { texture }
    }

    /// What to draw on.
    #[must_use]
    pub fn view(&self) -> TextureView {
        self.texture.create_view(&TextureViewDescriptor::default())
    }

    /// Reads what has been drawn.
    ///
    /// # Errors
    /// Fails when the graphics card does not answer.
    pub fn read(&self, graphics: &GraphicsDevice) -> Result<Picture, GraphicsError> {
        let size = self.texture.size();
        let row_length = size.width * BYTES_PER_PIXEL;
        let stored_row_length = row_length.next_multiple_of(COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = graphics.device.create_buffer(&BufferDescriptor {
            label: Some("picture copy"),
            size: u64::from(stored_row_length) * u64::from(size.height),
            usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = graphics
            .device
            .create_command_encoder(&CommandEncoderDescriptor::default());
        encoder.copy_texture_to_buffer(
            self.texture.as_image_copy(),
            TexelCopyBufferInfo {
                buffer: &buffer,
                layout: TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(stored_row_length),
                    rows_per_image: None,
                },
            },
            size,
        );
        graphics.queue.submit([encoder.finish()]);
        // The failure of the copy also makes the range unavailable, which is reported below.
        buffer.slice(..).map_async(MapMode::Read, |_| {});
        graphics.finish_work()?;
        let content = buffer.slice(..).get_mapped_range()?;
        let pixels = content
            .chunks(stored_row_length as usize)
            .flat_map(|row| &row[..row_length as usize])
            .copied()
            .collect();
        Ok(Picture {
            size: [size.width, size.height],
            pixels,
        })
    }
}
