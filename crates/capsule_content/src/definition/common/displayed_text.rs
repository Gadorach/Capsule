use serde::{Deserialize, Serialize};

use super::LocalisedText;

/// A text that is the same in every language, or that each language has its own of.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum DisplayedText {
    /// The same everywhere, as a name often is.
    Common(String),
    /// One for each language.
    Localised(LocalisedText),
}

impl DisplayedText {
    /// The text in the first of `languages` it exists in, or else in any language.
    pub fn in_languages<'a>(&self, languages: impl IntoIterator<Item = &'a str>) -> &str {
        match self {
            Self::Common(text) => text,
            Self::Localised(text) => text.in_languages(languages).unwrap_or_default(),
        }
    }
}

impl Default for DisplayedText {
    fn default() -> Self {
        Self::Common(String::new())
    }
}
