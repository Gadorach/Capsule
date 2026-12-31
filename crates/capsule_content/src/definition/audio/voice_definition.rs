use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::VoiceClip;

/// The voice of someone.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VoiceDefinition {
    /// Number the game knows the speaker by, or nothing when only the identifier is used.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<i64>,
    /// What the speaker says, by the number or the name of the clip.
    #[serde(default)]
    pub clips: BTreeMap<String, VoiceClip>,
    /// Clips to choose from in battle for each occasion, by manner of speaking.
    ///
    /// A clip that does not exist, whose name is empty, says nothing.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lines: Vec<BTreeMap<String, Vec<String>>>,
}
