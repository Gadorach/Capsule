/// The model the player has chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CatalogueChoice {
    /// Its position in the list.
    pub entry: usize,
    /// The position of its file.
    pub variant: usize,
}
