use serde::{Deserialize, Serialize};

use crate::definition::common::{DefinitionId, LocalisedText};

/// What the screens tell about a borg, apart from its numbers in battle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BorgSheet {
    /// Height the camera looks at when the borg is shown alone, for a borg of the usual size.
    pub height: f32,
    /// Size of the borg when it is shown alone.
    pub size: f32,
    /// How high it then is above the place where a borg is shown.
    pub rise: f32,
    /// Position of its way to fight among the texts.
    pub style: i32,
    /// How it moves in the air, from 1, or 0 when nothing is told.
    pub flight: i32,
    /// Position of its way to jump among the texts, negative when nothing is told.
    pub jump: i32,
    /// Marks from 0 to its strengths, in the order of their lines.
    pub strengths: Vec<i32>,
    /// Mark of each of its attacks, negative when it has not the attack.
    pub attacks: Vec<i32>,
    /// The borg whose texts on the disc stand for those that it does not have.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub like: Option<DefinitionId>,
    /// What its page says of it, for a borg the disc has no text of.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub story: Option<LocalisedText>,
    /// Names of its attacks, in the order of their marks, for a borg the disc has no text of.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub attack_names: Vec<LocalisedText>,
}

impl Default for BorgSheet {
    fn default() -> Self {
        Self {
            height: 0.0,
            size: 1.0,
            rise: 0.0,
            style: 0,
            flight: 0,
            jump: 0,
            strengths: Vec::new(),
            attacks: Vec::new(),
            like: None,
            story: None,
            attack_names: Vec::new(),
        }
    }
}
