use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::common::{DefinitionId, LocalisedText};

const NEUTRAL: f32 = 1.0;

/// What borgs of an affinity are weak or resistant to.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AffinityDefinition {
    /// Displayed name.
    #[serde(default)]
    pub name: LocalisedText,
    /// Damage multiplier for each affinity of the attacker, 1 when absent.
    #[serde(default)]
    pub damage_from: BTreeMap<DefinitionId, f32>,
}

impl AffinityDefinition {
    /// Damage multiplier when the attacker has the affinity `attacker`.
    #[must_use]
    pub fn multiplier(&self, attacker: &DefinitionId) -> f32 {
        self.damage_from.get(attacker).copied().unwrap_or(NEUTRAL)
    }
}
