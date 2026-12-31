use serde::{Deserialize, Serialize};

/// What a movement changes of a joint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChannelKind {
    /// Its position from its parent.
    Position,
    /// Its angles.
    Rotation,
    /// Its size.
    Size,
}

impl ChannelKind {
    /// Everything a movement can change.
    pub const ALL: [Self; 3] = [Self::Position, Self::Rotation, Self::Size];
}
