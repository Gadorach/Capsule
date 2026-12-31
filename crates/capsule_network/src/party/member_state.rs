use serde::{Deserialize, Serialize};

/// What somebody of a party does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MemberState {
    /// Something of their own.
    Away,
    /// Nothing but to wait for the others.
    Ready,
    /// The game that the party has started.
    Playing,
}
