use serde::{Deserialize, Serialize};

/// Where a clip is stored in a borg's animation file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClipKey {
    /// Group of clips.
    pub group: u8,
    /// Position in the group, empty positions included.
    pub index: u8,
}
