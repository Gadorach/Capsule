use serde::{Deserialize, Serialize};

/// A way out of every action with one of some stances.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuleTransition {
    /// Stances it is open from.
    pub stances: Vec<String>,
    /// Role of the next action.
    pub to: String,
    /// Expression that gives the borg the unit turns into first, `to` being then a role of that borg.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub form: Option<String>,
    /// Expression that is true when the unit takes this way out.
    pub when: String,
    /// The highest priority is tried first, along with the ways out of the action.
    #[serde(default)]
    pub priority: i32,
}
