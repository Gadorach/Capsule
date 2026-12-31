use std::collections::BTreeMap;

use capsule_disc::executable::Address;
use serde::Deserialize;

/// Where a version of the game keeps what the machine plays with.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MindTables {
    /// Times between two decisions, by decision, each address being the one of a table by commander.
    pub waits: BTreeMap<String, Address>,
    /// Lists one value of which is drawn, by name.
    pub lists: BTreeMap<String, Address>,
}
