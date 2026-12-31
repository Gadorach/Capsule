/// A file stored in an archive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AfsEntry {
    /// Name the archive's directory gives the file.
    pub name: String,
    /// Position of the first byte in the disc image.
    pub offset: u64,
    /// Size in bytes.
    pub size: u64,
}
