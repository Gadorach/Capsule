use capsule_content::layer::DefinitionKey;
use capsule_model::text::MarkedText;
use toml::Value;

/// A value that a field can have, with what the player reads.
#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    /// The value.
    pub value: Value,
    /// What the player reads.
    pub label: String,
    /// The text of the game that it stands for, if it is one.
    pub said: Option<MarkedText>,
    /// Red, green and blue of the colour that it stands for, up to 1.
    pub colour: Option<[f32; 3]>,
    /// The definition that it names, if it is one.
    pub names: Option<DefinitionKey>,
}
