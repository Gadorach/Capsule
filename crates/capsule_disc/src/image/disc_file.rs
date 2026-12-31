/// A file stored on the disc.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscFile {
    /// Name of the file, without its folders.
    pub name: String,
    /// Position of the first byte in the image.
    pub offset: u64,
    /// Size in bytes.
    pub size: u64,
}
