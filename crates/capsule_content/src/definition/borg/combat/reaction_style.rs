use serde::{Deserialize, Serialize};

/// How the body of a borg shows that a hit interrupts it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReactionStyle {
    /// It has movements of its own for low hits and for hits across the body.
    #[default]
    Full,
    /// Like `full`, and a hit in the air makes it roll back to its feet unless it throws it.
    Rolling,
    /// It only has one movement for each side a hit comes from.
    Plain,
    /// Like `plain`, and a hit in the air only pushes it back unless it throws it.
    Floating,
    /// Nothing interrupts it.
    Unmoved,
}
