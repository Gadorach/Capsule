use serde::{Deserialize, Serialize};

use super::audio::SoundName;
use super::common::DefinitionId;

/// How two units of a team become one borg, which one of them moves while the other one only attacks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FusionRules {
    /// Ticks they stay one borg.
    pub ticks: u32,
    /// Role of the action that brings them together.
    pub meeting: String,
    /// Role of the first action of the borg they are, if that borg has one.
    ///
    /// Only the two units move until its end.
    pub showing: String,
    /// What is heard when they start.
    #[serde(default)]
    pub sound: Option<SoundName>,
    /// How the lights change when they start.
    #[serde(default)]
    pub light_fade: Option<DefinitionId>,
    /// What is seen where they part.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parting_effect: Option<DefinitionId>,
    /// What is heard there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parting_sound: Option<SoundName>,
    /// Stances of the borg they are during which they cannot part.
    pub holding_stances: Vec<String>,
}
