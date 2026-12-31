use serde::{Deserialize, Serialize};

/// How small and how large a hit can make a borg.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SizeBounds {
    /// Number of its scale of sizes in the rules.
    pub scale: usize,
    /// Place of its smallest size in that scale.
    pub least: usize,
    /// Place of its largest size in that scale.
    pub most: usize,
}
