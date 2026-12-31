use std::collections::BTreeMap;

use capsule_disc::executable::Address;
use serde::Deserialize;

/// Where some texts are, one by one.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PhraseSource {
    /// The texts, in the order of the rows.
    pub places: Vec<Address>,
    /// Whether the texts are only letters, one after the other, as those a player writes.
    #[serde(default)]
    pub is_alphabet: bool,
    /// Combining accent for each sign written before a letter.
    #[serde(default)]
    pub accents: BTreeMap<char, char>,
}
