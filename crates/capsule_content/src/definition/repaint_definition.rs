use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::common::ListPosition;
use crate::asset::{AssetName, AssetReference};

/// Pictures of a file that others take the place of, whatever their sizes are.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RepaintDefinition {
    /// The file.
    pub scene: AssetReference,
    /// The new pictures, by the position of those they replace among the pictures of the file.
    pub pictures: BTreeMap<ListPosition, AssetName>,
}
