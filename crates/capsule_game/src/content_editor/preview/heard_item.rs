use capsule_content::layer::DefinitionKey;

/// Something that the player can hear by itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeardItem {
    /// The definition.
    pub key: DefinitionKey,
    /// The name under which it is in this definition, or nothing for the whole definition.
    pub entry: String,
}

impl HeardItem {
    /// Everything that a definition has.
    pub const fn whole(key: DefinitionKey) -> Self {
        Self {
            key,
            entry: String::new(),
        }
    }
}
