/// Where the pixels of a texture are in a file, and how they are written.
#[derive(Debug, Clone, Copy)]
pub(super) struct StoredImage {
    pub(super) width: usize,
    pub(super) height: usize,
    pub(super) format: u32,
    /// Position of the first pixel.
    pub(super) texels: usize,
}
