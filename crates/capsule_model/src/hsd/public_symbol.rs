/// A named entry point of an archive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublicSymbol {
    /// Name of the entry point.
    pub name: String,
    /// Position of the structure it names.
    pub offset: usize,
}
