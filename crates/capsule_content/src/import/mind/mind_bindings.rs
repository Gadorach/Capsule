use std::collections::BTreeMap;

use serde::Deserialize;

use crate::definition::common::DefinitionId;
use crate::import::record::FieldKind;

/// How the disc becomes the tables the minds read.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MindBindings {
    /// Table that receives the times between two decisions, by commander.
    pub waits: DefinitionId,
    /// Number of commanders that have such times.
    pub commander_count: u32,
    /// Number of levels of play.
    pub level_count: u32,
    /// Number of times one of which is drawn.
    pub draw_count: u32,
    /// Table that receives the lists.
    pub lists: DefinitionId,
    /// What each list holds.
    pub list_contents: BTreeMap<String, ListBinding>,
}

/// What a list holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ListBinding {
    /// What its values are made of.
    pub kind: FieldKind,
    /// Number of values.
    pub count: u32,
}
