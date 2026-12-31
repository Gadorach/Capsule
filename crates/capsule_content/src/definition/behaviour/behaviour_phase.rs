use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::EndCause;
use crate::definition::action::{Assignments, TransitionDefinition};

/// Something a projectile does until a transition makes it do something else.
///
/// The transitions are followed before each movement and after it.
/// They lead to other phases, and `end` makes the projectile disappear.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BehaviourPhase {
    /// What does not end the projectile, only the transitions deciding what happens then.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub endures: Vec<EndCause>,
    /// Whether it lets the next thing of its unit hear what this one calls.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub ignores_calls: bool,
    /// Whether what can pull the projectile does during this phase, or nothing for when it is not still.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_pulled: Option<bool>,
    /// What changes when the phase starts.
    #[serde(skip_serializing_if = "Assignments::is_empty")]
    pub enter: Assignments,
    /// What changes at every tick, after the movement.
    #[serde(skip_serializing_if = "Assignments::is_empty")]
    pub tick: Assignments,
    /// What changes when the phase ends.
    #[serde(skip_serializing_if = "Assignments::is_empty")]
    pub leave: Assignments,
    /// Ways out of the phase, by name.
    pub transitions: BTreeMap<String, TransitionDefinition>,
}
