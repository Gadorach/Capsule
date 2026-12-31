use super::imported_step::ImportedStep;

/// A whole script of the disc.
#[derive(Debug, Clone, PartialEq, Default)]
pub(super) struct ImportedSequence {
    pub(super) steps: Vec<ImportedStep>,
    /// Step that follows the last one.
    pub(super) repeats_from: Option<usize>,
}
