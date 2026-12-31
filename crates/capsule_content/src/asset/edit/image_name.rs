use serde::{Deserialize, Serialize};

/// What is written of an image for people to read.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct ImageName {
    /// The name the player has given it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) name: Option<String>,
}
