use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// The language of a text that is not in those of the player.
const COMMON_LANGUAGE: &str = "en";

/// A text in several languages, by language code such as `fr`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct LocalisedText(pub BTreeMap<String, String>);

impl LocalisedText {
    /// The text in the first of `languages` it exists in, or else in English, or in any language.
    pub fn in_languages<'a>(&self, languages: impl IntoIterator<Item = &'a str>) -> Option<&str> {
        languages
            .into_iter()
            .chain([COMMON_LANGUAGE])
            .find_map(|language| self.0.get(language))
            .or_else(|| self.0.values().next())
            .map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_known_language_wins() {
        let text = LocalisedText(BTreeMap::from([
            ("de".to_owned(), "Der Ninja".to_owned()),
            ("en".to_owned(), "Ninja".to_owned()),
            ("ja".to_owned(), "ニンジャ".to_owned()),
        ]));
        assert_eq!(text.in_languages(["fr", "en"]), Some("Ninja"));
        assert_eq!(text.in_languages(["ja", "en"]), Some("ニンジャ"));
        assert_eq!(text.in_languages(["fr"]), Some("Ninja"));
        let german = LocalisedText(BTreeMap::from([("de".to_owned(), "Der Ninja".to_owned())]));
        assert_eq!(german.in_languages(["fr"]), Some("Der Ninja"));
        assert_eq!(LocalisedText::default().in_languages(["fr"]), None);
    }
}
