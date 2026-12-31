use serde::{Deserialize, Serialize};

/// The units that wait for the end of what a camera shows, the last kinds including the first ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AwaitedUnits {
    /// None of them.
    #[default]
    Nobody,
    /// Those that have just become giants, before anyone plays them.
    Giants,
    /// All of them: nobody plays, and those that have just come do not start to be played.
    Everyone,
}

impl AwaitedUnits {
    /// Whether a unit that has just come waits.
    #[must_use]
    pub const fn include(self, is_giant: bool) -> bool {
        match self {
            Self::Nobody => false,
            Self::Giants => is_giant,
            Self::Everyone => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn those_who_wait_for_everyone_wait_for_the_giants_too() {
        assert!(AwaitedUnits::Everyone > AwaitedUnits::Giants);
        assert!(AwaitedUnits::Giants.include(true) && !AwaitedUnits::Giants.include(false));
        assert!(AwaitedUnits::Everyone.include(false) && !AwaitedUnits::Nobody.include(true));
    }
}
