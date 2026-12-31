use wgpu::TextureFormat;

/// What the pixels of a picture are made of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PixelFormat {
    /// How their colours are stored.
    pub colour: TextureFormat,
    /// Samples per pixel, which smooth the edges, 1 leaving them as they are.
    pub samples: u32,
}
