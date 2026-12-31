use std::collections::BTreeMap;

use serde::Deserialize;

use super::NameSource;

/// Where a list of texts is.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TextListSource {
    /// Number of texts.
    pub count: u32,
    /// Whether the texts are only letters, one after the other, as in the files of texts.
    #[serde(default)]
    pub is_alphabet: bool,
    /// The list in each language.
    pub languages: BTreeMap<String, NameSource>,
}
