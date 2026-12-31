use serde::Deserialize;

use crate::definition::common::DefinitionId;

/// How the disc becomes rules.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RulesBindings {
    /// Rules that receive the tables of the disc.
    pub id: DefinitionId,
    /// Number of hits in a row the resistance to them depends on.
    pub combo_length: u32,
    /// Number of commanders that change what the hits gather, the first one being nobody.
    pub gaining_commanders: u32,
    /// Number of damage curves of each kind.
    pub damage_curves: u32,
    /// Number of steps of each curve.
    pub damage_steps: u32,
    /// Number of levels of what changes the tempo of the units.
    pub tempo_levels: u32,
    /// Number of sizes of each scale of sizes.
    pub size_levels: u32,
    /// Place in those scales of the size every unit starts at.
    pub usual_size: usize,
}
