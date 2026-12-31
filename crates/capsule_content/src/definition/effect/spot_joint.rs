use serde::{Deserialize, Serialize};

/// A joint of a unit, whatever its body is like.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum SpotJoint {
    /// The one that has this number.
    Numbered(usize),
    /// One that each body has.
    Named(NamedJoint),
}

/// A joint each body has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NamedJoint {
    /// The one of its head, or of what stands for it.
    Head,
    /// The one of its trunk.
    Trunk,
}
