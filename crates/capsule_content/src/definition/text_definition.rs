use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::common::LocalisedText;

/// Texts of the interface, by name.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct TextDefinition(pub BTreeMap<String, LocalisedText>);
