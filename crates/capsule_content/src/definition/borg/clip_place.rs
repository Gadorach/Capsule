use serde::{Deserialize, Serialize};

/// Where a clip is in an animation file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClipPlace {
    /// Its name, or nothing to find it by its position.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Group of clips in the file.
    #[serde(default)]
    pub group: u8,
    /// Position in the group.
    #[serde(default)]
    pub index: u8,
}

/// Clips of the same length that show an upper body turned to a side.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TurnedClips {
    /// Turned by a quarter of a turn to the left.
    pub left: ClipPlace,
    /// Turned by a quarter of a turn to the right.
    pub right: ClipPlace,
}
