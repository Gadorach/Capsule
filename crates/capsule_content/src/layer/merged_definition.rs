use toml::Table;

/// A definition completed by every layer.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MergedDefinition {
    /// What it contains.
    pub table: Table,
    /// Names of the layers that contributed, in order.
    pub layers: Vec<String>,
    /// Whether it may miss fields, as it completes or copies what is only in a mod that is off.
    pub is_partial: bool,
}
