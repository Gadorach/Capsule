use serde::{Deserialize, Serialize};

/// Who shows a part of a unit that can have a double beside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PartBearer {
    /// The unit.
    #[default]
    Unit,
    /// Its double.
    Double,
    /// The two of them.
    Both,
}

impl PartBearer {
    /// Whether the unit is the one that shows it.
    #[must_use]
    pub const fn is_unit(self) -> bool {
        matches!(self, Self::Unit | Self::Both)
    }

    /// Whether the double shows it.
    #[must_use]
    pub const fn is_double(self) -> bool {
        matches!(self, Self::Double | Self::Both)
    }
}
