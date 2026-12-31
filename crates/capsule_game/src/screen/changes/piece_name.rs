use capsule_content::asset::AssetReference;

/// A piece of a file.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PieceName {
    /// The file, in its own colours.
    pub file: AssetReference,
    /// Position of the piece in the file.
    pub piece: usize,
}

impl PieceName {
    /// The piece at a position in a file, whatever the colours it is shown in are.
    pub fn new(file: &AssetReference, piece: usize) -> Self {
        let file = AssetReference {
            dye: None,
            ..file.clone()
        };
        Self { file, piece }
    }

    /// Whether this is the piece at a position in a file.
    pub fn is(&self, file: &AssetReference, piece: usize) -> bool {
        self.piece == piece && self.file.is_file_of(file)
    }
}
