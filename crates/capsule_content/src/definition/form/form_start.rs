use serde::{Deserialize, Serialize};
use toml::{Table, Value};

use super::{FormAddress, FormOwner};
use crate::definition::common::DefinitionId;
use crate::place::FieldPlace;

/// What makes a new definition.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FormStart {
    /// The definition that one is a copy of when the player chooses none, for the kinds that need one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<DefinitionId>,
    /// What it has when it is a copy of nothing.
    #[serde(default, skip_serializing_if = "Table::is_empty")]
    pub values: Table,
    /// What it has when it is a copy, besides what it copies.
    #[serde(default, skip_serializing_if = "Table::is_empty")]
    pub copy_values: Table,
    /// The fields of what it copies that it does not have.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub copy_without: Vec<String>,
    /// Where it has the name that the player gives, or nothing when only its identifier tells it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub named: Option<FieldPlace>,
    /// The number it gets, which `{number}` stands for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<FreeNumber>,
    /// What other definitions say of it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub with: Vec<FormCompanion>,
}

/// The first number that is free.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FreeNumber {
    /// The definition whose fields have the numbers that are taken.
    pub taken: FormOwner,
}

/// What another definition says of a new one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FormCompanion {
    /// The place that says it, which is the end of a list when it is one.
    pub to: FormAddress,
    /// What it says.
    pub value: Value,
}
