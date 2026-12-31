use super::CatalogueChoice;

/// What the player does with the list of the models.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CatalogueOutcome {
    /// Open a model.
    Open(CatalogueChoice),
    /// Add one of their files to the models.
    Import,
    /// Close the list.
    Leave,
}
