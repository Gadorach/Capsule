use serde::Deserialize;

use crate::definition::common::DefinitionId;

/// How the disc becomes ways to show for a moment what a unit does.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShotBindings {
    /// The identifiers of the groups of shots, in order: the first one is the one the sequences call 1.
    pub ids: Vec<DefinitionId>,
    /// Ticks a shot lasts at most when the disc gives no number.
    pub longest_ticks: u32,
}
