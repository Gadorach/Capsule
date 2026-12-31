use wgpu::{
    Device, Extent3d, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureView,
    TextureViewDescriptor,
};

use crate::pipeline::{DEPTH_FORMAT, PixelFormat};

/// What the graphics card draws on before the samples of each pixel are mixed.
#[derive(Debug)]
pub(super) struct FrameAttachments {
    /// The samples of the colours, or nothing when a pixel has a single one, which goes straight to the picture.
    pub(super) colour: Option<TextureView>,
    pub(super) depth: TextureView,
    pub(super) size: [u32; 2],
    pub(super) samples: u32,
}

impl FrameAttachments {
    /// Attachments for a picture.
    pub(super) fn new(device: &Device, size: [u32; 2], format: PixelFormat) -> Self {
        let attachment = |label, stored: TextureFormat| {
            let texture = device.create_texture(&TextureDescriptor {
                label: Some(label),
                size: Extent3d {
                    width: size[0],
                    height: size[1],
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: format.samples,
                dimension: TextureDimension::D2,
                format: stored,
                usage: TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
            texture.create_view(&TextureViewDescriptor::default())
        };
        Self {
            colour: (format.samples > 1).then(|| attachment("samples", format.colour)),
            depth: attachment("depths", DEPTH_FORMAT),
            size,
            samples: format.samples,
        }
    }
}
