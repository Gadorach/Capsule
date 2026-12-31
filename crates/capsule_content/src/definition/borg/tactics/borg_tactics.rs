use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::AttackTactics;

/// What the machine knows about a borg when it plays it.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BorgTactics {
    /// Number of the way the borg is moved.
    pub form: u32,
    /// Distance from its target it goes to.
    pub distance: f32,
    /// Its attacks, by name.
    pub attacks: BTreeMap<String, AttackTactics>,
}
