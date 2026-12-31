use serde::{Deserialize, Serialize};

/// What becomes of the level of a condition when a unit receives it again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConditionStacking {
    /// The last one is the one that counts.
    #[default]
    Last,
    /// The highest one is the one that counts.
    Highest,
    /// Both count.
    Sum,
}

impl ConditionStacking {
    /// Level of a condition after the unit has received it again.
    #[must_use]
    pub fn combine(self, level: i32, received: i32) -> i32 {
        match self {
            Self::Last => received,
            Self::Highest => level.max(received),
            Self::Sum => level.saturating_add(received),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_levels_replace_each_other_or_add_up() {
        assert_eq!(ConditionStacking::Last.combine(3, 1), 1);
        assert_eq!(ConditionStacking::Highest.combine(3, 1), 3);
        assert_eq!(ConditionStacking::Sum.combine(3, -5), -2);
    }
}
