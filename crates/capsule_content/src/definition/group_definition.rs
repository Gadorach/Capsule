use serde::{Deserialize, Serialize};

use super::common::DefinitionId;

/// Borgs one of which is drawn.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GroupDefinition {
    /// The borgs.
    pub borgs: Vec<DefinitionId>,
}
