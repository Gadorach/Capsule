use serde::{Deserialize, Serialize};
use toml::Value;

use super::{ChoiceSource, FormChoice, FormFile, FormOwner, FormPiece};
use crate::definition::common::DefinitionId;
use crate::place::FieldPlace;

/// How the editor shows a field.
///
/// What is not told is what the values of the other definitions show.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FormField {
    /// Where the field is, in which `{id}` stands for the name of the definition that is shown.
    pub at: FieldPlace,
    /// The definition that has it, when it is another one than the one that is shown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub of: Option<FormOwner>,
    /// The text of the editor that names it, the last name of its place being used when nothing is told.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The form of the table it has, or of the tables of the list it has.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub form: Option<DefinitionId>,
    /// Whether it has something under each name of its choice, the form being that of each of them.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_keyed: bool,
    /// The values it can have, or those of the list it has.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<FormChoice>,
    /// Where more of these values come from.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub from: Vec<ChoiceSource>,
    /// The pieces of models that show the colour of each of these values, when they are numbers, starting with the one the editor shows beside them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub seen_on: Vec<FormPiece>,
    /// The least and the greatest number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub range: Option<[f64; 2]>,
    /// The text of the editor that tells what a number counts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    /// What a new value is, or a new item of the list it has.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new: Option<Value>,
    /// The file that the player can bring, where it names one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<FormFile>,
    /// The fields beside this one that go away once the player changes it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub without: Vec<String>,
    /// Whether the player can write a text in the place of the number of one that the disc has.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_written: bool,
    /// The palette of the colours that the letters of its text can have.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub palette: Option<DefinitionId>,
    /// What the player only says to be in the list it has or not, a new item being what puts it there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub holds: Option<Value>,
    /// Texts of the editor that name the items of the list it has, the last one being for all the others.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<String>,
}
