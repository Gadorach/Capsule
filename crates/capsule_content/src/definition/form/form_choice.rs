use serde::{Deserialize, Serialize};
use toml::Value;

/// A value that a field can have.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FormChoice {
    /// The value.
    pub value: Value,
    /// The text of the editor that tells what it is, its own text being used when nothing is told.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Whether it stands for nothing, which the names that are made of several fields do not tell.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_blank: bool,
    /// Red, green and blue of the colour that it stands for, up to 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colour: Option<[f32; 3]>,
}
