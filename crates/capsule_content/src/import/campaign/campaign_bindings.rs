use std::collections::BTreeMap;

use serde::Deserialize;

use crate::definition::common::DefinitionId;
use crate::import::record::{RecordBinding, TableBinding};

/// How the disc becomes a campaign.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CampaignBindings {
    /// Fields of the description of a mission.
    pub mission: RecordBinding,
    /// Fields of what a scene changes on the map.
    pub event_mark: RecordBinding,
    /// What the campaign can check.
    pub conditions: Vec<CodeBinding>,
    /// What can happen in a scene.
    pub steps: Vec<CodeBinding>,
    /// What can happen in a dialogue before a battle.
    pub dialogue: Vec<CodeBinding>,
    /// Dialogues that belong to no mission, by the names of the tables that receive them.
    pub lessons: BTreeMap<DefinitionId, u32>,
    /// What the operands with some names refer to.
    pub operand_kinds: BTreeMap<String, OperandKind>,
    /// Number of commanders.
    pub commander_count: u32,
    /// Number of groups of borgs.
    pub group_count: u32,
    /// Palette that receives the colours of the letters.
    pub palette: DefinitionId,
    /// Number of colours of the letters.
    pub colour_count: u32,
    /// Tables only the scripts understand.
    #[serde(default)]
    pub tables: BTreeMap<DefinitionId, TableBinding>,
}

/// A code of the disc.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CodeBinding {
    /// The code.
    pub code: u8,
    /// Its name.
    pub name: String,
    /// Names of what comes after it.
    #[serde(default)]
    pub operands: Vec<String>,
    /// What a bit of an operand means, if one is apart.
    #[serde(default)]
    pub mark: Option<OperandMark>,
}

/// A bit of an operand that means something else.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OperandMark {
    /// The operand the bit is taken from.
    pub operand: String,
    /// The only bit that is set.
    pub bit: u16,
    /// Name of the field that is true when the bit is there.
    pub name: String,
}

/// What an operand refers to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OperandKind {
    /// A mission.
    Mission,
    /// A scene.
    Event,
    /// A borg.
    Borg,
    /// A commander.
    Commander,
}
