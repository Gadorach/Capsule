use super::{ModelFigure, ModelKind, ModelVariant};

/// A model of the list, with the files that show it in each of its colours.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelEntry {
    /// What it is for.
    pub kind: ModelKind,
    /// Its displayed name.
    pub name: String,
    /// Its identifier, or what it belongs to.
    pub detail: String,
    /// Its files, the usual one coming first.
    pub variants: Vec<ModelVariant>,
    /// How the game shows it.
    pub figure: ModelFigure,
}
