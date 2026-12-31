use serde::{Deserialize, Serialize};

/// A comparison between a pixel's alpha and a reference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Comparison {
    /// Never passes.
    Never,
    /// Passes below the reference.
    Less,
    /// Passes at the reference.
    Equal,
    /// Passes up to the reference.
    LessOrEqual,
    /// Passes above the reference.
    Greater,
    /// Passes anywhere but at the reference.
    NotEqual,
    /// Passes from the reference up.
    GreaterOrEqual,
    /// Always passes.
    #[default]
    Always,
}

impl From<u8> for Comparison {
    fn from(function: u8) -> Self {
        match function {
            0 => Self::Never,
            1 => Self::Less,
            2 => Self::Equal,
            3 => Self::LessOrEqual,
            4 => Self::Greater,
            5 => Self::NotEqual,
            6 => Self::GreaterOrEqual,
            _ => Self::Always,
        }
    }
}

/// How the results of two comparisons are joined.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Join {
    /// Both must pass.
    #[default]
    And,
    /// One must pass.
    Or,
    /// Exactly one must pass.
    Different,
    /// Both must give the same result.
    Same,
}

impl From<u8> for Join {
    fn from(operation: u8) -> Self {
        match operation {
            1 => Self::Or,
            2 => Self::Different,
            3 => Self::Same,
            _ => Self::And,
        }
    }
}

/// The condition a pixel's alpha must meet to be drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AlphaTest {
    /// Two comparisons, each with its reference.
    pub comparisons: [(Comparison, u8); 2],
    /// How their results are joined.
    pub join: Join,
}
