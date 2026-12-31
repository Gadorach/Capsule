use serde::Deserialize;

/// A colour of the borgs.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ColourBinding {
    /// Name of the colour.
    pub id: String,
    /// Position of the model in the container of a borg.
    pub entry: usize,
}
