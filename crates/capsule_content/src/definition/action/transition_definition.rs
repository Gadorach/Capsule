use serde::{Deserialize, Serialize};

/// A way out of an action.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TransitionDefinition {
    /// Role of the next action, which each borg fills with an action of its own.
    ///
    /// The role `end` stops an action of the upper body.
    pub to: String,
    /// Expression that gives the borg the unit turns into first, `to` being then a role of that borg.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub form: Option<String>,
    /// Expression that is true when the unit takes this way out.
    pub when: String,
    /// The highest priority is tried first.
    #[serde(default)]
    pub priority: i32,
    /// Whether it is how the action ends by itself.
    ///
    /// Such a way out is taken before anything else in the tick, in which the unit can already start something new.
    #[serde(default)]
    pub is_end: bool,
}
