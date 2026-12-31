use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{ActionLayer, Assignments, Motion, TransitionDefinition};

/// Something a unit does until a transition makes it do something else.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActionDefinition {
    /// Clip to play, by its name in the borg, or nothing to keep the current one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clip: Option<String>,
    /// Whether the borg tells what the action does, with a plan for each role it has the action in.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_planned: bool,
    /// Part of the unit the action takes.
    #[serde(default)]
    pub layer: ActionLayer,
    /// Name the rules know the position of the unit by, such as `running`, or nothing.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub stance: String,
    /// For an action of the upper body, stances of the legs it goes on with, or nothing for all of them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub legs: Vec<String>,
    /// For an action of the upper body, stances of the legs that end when it starts.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stops_legs: Vec<String>,
    /// How the unit moves.
    #[serde(default)]
    pub motion: Motion,
    /// Whether it uses the last push of the stick, which starts nothing else then.
    #[serde(default)]
    pub spends_push: bool,
    /// Whether the unit lands as soon as its pose puts its feet under the floor, before it moves again.
    #[serde(default)]
    pub lands_in_pose: bool,
    /// When it goes on deciding while a hit holds the unit, or nothing when it always waits for the end of the hit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub goes_on_held: Option<String>,
    /// Whether the speeds stay under the limits of the borg.
    #[serde(default)]
    pub is_limited: bool,
    /// Ticks before these limits count.
    #[serde(default)]
    pub limited_after: u32,
    /// What changes when the action starts.
    #[serde(default, skip_serializing_if = "Assignments::is_empty")]
    pub enter: Assignments,
    /// What changes as a tick begins, before its clip goes on.
    #[serde(default, skip_serializing_if = "Assignments::is_empty")]
    pub begin: Assignments,
    /// What changes at every tick.
    #[serde(default, skip_serializing_if = "Assignments::is_empty")]
    pub tick: Assignments,
    /// What changes when the action ends.
    #[serde(default, skip_serializing_if = "Assignments::is_empty")]
    pub leave: Assignments,
    /// Ways out of the action, by name.
    #[serde(default)]
    pub transitions: BTreeMap<String, TransitionDefinition>,
    /// Free values the scripts of mods can read.
    #[serde(default)]
    pub extra: toml::Table,
}
