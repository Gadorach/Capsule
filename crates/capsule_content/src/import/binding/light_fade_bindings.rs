use serde::Deserialize;

use crate::definition::common::DefinitionId;

/// How the disc becomes changes of the lights of a battle.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LightFadeBindings {
    /// The identifiers of the changes, in order.
    pub ids: Vec<DefinitionId>,
    /// Number of lights each of them has a colour for.
    pub light_count: u32,
}
