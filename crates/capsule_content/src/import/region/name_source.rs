use std::collections::BTreeMap;

use capsule_disc::executable::Address;
use serde::Deserialize;

/// Where names are, and how their accents are written.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NameSource {
    /// Names by family.
    pub table: Address,
    /// Combining accent for each sign written before a letter.
    #[serde(default)]
    pub accents: BTreeMap<char, char>,
}
