use serde::Deserialize;

use crate::import::BorgKind;

/// Trails that some borgs leave in the screens, and that their scripts never ask for.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShownTrails {
    /// The borgs.
    pub borgs: Vec<BorgKind>,
    /// The trails, by number.
    pub trails: Vec<u32>,
}
