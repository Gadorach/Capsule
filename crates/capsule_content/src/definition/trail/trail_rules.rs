use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{TrailPicture, TrailTint};

/// What the trails of all the weapons have in common.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TrailRules {
    /// Pictures that show them.
    pub pictures: Vec<TrailPicture>,
    /// Colours that replace their own, by the colour of the borg.
    pub tints: BTreeMap<String, TrailTint>,
}
