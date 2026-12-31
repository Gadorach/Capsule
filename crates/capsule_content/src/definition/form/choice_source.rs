use serde::{Deserialize, Serialize};

use crate::asset::AssetReference;
use crate::definition::DefinitionKind;
use crate::definition::common::DefinitionId;
use crate::layer::DefinitionKey;
use crate::place::FieldPlace;

/// Where the values that a field can have come from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ChoiceSource {
    /// All the definitions of a kind.
    Definitions(DefinitionSource),
    /// The texts of a file of the disc, by their positions.
    Messages(MessageSource),
    /// The positions of a list.
    Positions(PositionSource),
    /// The items of a list.
    Items(ItemSource),
    /// The names of what the definition itself has at a place.
    Keys(KeySource),
}

/// All the definitions of a kind.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DefinitionSource {
    /// The kind.
    pub definitions: DefinitionKind,
    /// Where each definition has the value that names it, its own name being used when nothing is told.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<FieldPlace>,
    /// Where each definition has the text that is shown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shows: Option<FieldPlace>,
    /// The field that those that cannot be chosen have.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub without: Option<FieldPlace>,
}

/// The texts of a file of the disc, by their positions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MessageSource {
    /// The file.
    pub messages: AssetReference,
    /// Position of their group in the file.
    #[serde(default)]
    pub group: usize,
}

/// The positions of a list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PositionSource {
    /// The list.
    pub positions: ListAddress,
    /// Where each item has the text that is shown, when it is a table.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shows: Option<FieldPlace>,
    /// What each item is, when nothing in the list tells it: the text of an item is the one of this name, then `_` and
    /// its position.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub named: Option<String>,
    /// What the items name, when they are not tables.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub items: Option<DefinitionSource>,
    /// Number of items that can be chosen, or nothing for all of them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<usize>,
}

/// The items of a list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ItemSource {
    /// The list.
    pub values: ListAddress,
}

/// The names of what the definition itself has at a place.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeySource {
    /// The table that has the names.
    pub keys: FieldPlace,
}

/// A list of a definition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ListAddress {
    /// The kind of the definition.
    pub kind: DefinitionKind,
    /// Its name.
    pub id: DefinitionId,
    /// Where the list is.
    pub at: FieldPlace,
}

impl ListAddress {
    /// The definition.
    #[must_use]
    pub fn key(&self) -> DefinitionKey {
        DefinitionKey {
            kind: self.kind,
            id: self.id.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layer::typed_text;

    #[derive(Debug, Deserialize)]
    struct Holder {
        from: Vec<ChoiceSource>,
    }

    #[test]
    fn each_source_is_known_by_its_first_field() {
        let holder: Holder = typed_text(
            "from = [\n\
             { definitions = 'commanders', value = 'number' },\n\
             { messages = { file = 'msg00.mdt' } },\n\
             { positions = { kind = 'tables', id = 'styles', at = 'rows' }, shows = 'text' },\n\
             { keys = 'strikes' },\n]",
        )
        .expect("sources");
        assert!(matches!(
            holder.from[..],
            [
                ChoiceSource::Definitions(_),
                ChoiceSource::Messages(_),
                ChoiceSource::Positions(_),
                ChoiceSource::Keys(_)
            ]
        ));
    }
}
