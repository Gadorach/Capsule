use serde::{Deserialize, Serialize};

use super::audio::SoundName;
use super::common::DefinitionId;

/// What happens when a unit stops the time of all the others.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TimeStopRules {
    /// What the unit is heard doing then.
    pub sound: Option<SoundName>,
    /// Effect the unit shows then.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub effect: Option<DefinitionId>,
    /// Whether each colour of the battle is seen as its opposite as long as the time is stopped.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub is_negative: bool,
}
