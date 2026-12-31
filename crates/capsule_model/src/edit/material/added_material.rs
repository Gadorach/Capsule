use serde::{Deserialize, Serialize};

use super::MaterialEdit;

/// A material that the file does not have, which comes after its own.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AddedMaterial {
    /// The material of the file it starts as, or nothing for a white one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<usize>,
    /// What is changed in it.
    pub changes: MaterialEdit,
}
