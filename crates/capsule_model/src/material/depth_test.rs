use serde::{Deserialize, Serialize};

/// Where a surface has to be, from what was drawn before it, to be drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DepthTest {
    /// In front, or at the same place.
    #[default]
    InFront,
    /// Behind, or at the same place.
    Behind,
    /// Anywhere.
    Anywhere,
}

impl From<u8> for DepthTest {
    fn from(function: u8) -> Self {
        const GREATER: u8 = 4;
        const GREATER_OR_EQUAL: u8 = 6;
        const ALWAYS: u8 = 7;
        match function {
            GREATER | GREATER_OR_EQUAL => Self::Behind,
            ALWAYS => Self::Anywhere,
            _ => Self::InFront,
        }
    }
}
