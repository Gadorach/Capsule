use serde::Deserialize;

use crate::definition::common::DefinitionId;

/// How the disc becomes colours added to the units for a moment.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GlowBindings {
    /// The identifiers of these colours, in order.
    pub ids: Vec<DefinitionId>,
}
