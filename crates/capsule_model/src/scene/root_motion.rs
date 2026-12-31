use crate::animation::ChannelKind;

/// How much the first joint of a piece does of what its movement says, from the least to the most.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum RootMotion {
    /// It stays at rest.
    Still,
    /// Its position goes from its rest as far as the movement goes from its start, and it neither turns nor grows.
    Travel,
    /// It does all of it.
    #[default]
    Whole,
}

impl RootMotion {
    /// Whether it follows something of the movement.
    #[must_use]
    pub const fn plays(self, kind: ChannelKind) -> bool {
        match self {
            Self::Still => false,
            Self::Travel => matches!(kind, ChannelKind::Position),
            Self::Whole => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_root_that_travels_does_not_turn() {
        let played = |motion: RootMotion| ChannelKind::ALL.map(|kind| motion.plays(kind));
        assert_eq!(played(RootMotion::Still), [false; 3]);
        assert_eq!(played(RootMotion::Travel), [true, false, false]);
        assert_eq!(played(RootMotion::Whole), [true; 3]);
    }

    #[test]
    fn the_use_that_plays_the_most_is_the_greatest() {
        let mut motions = [RootMotion::Whole, RootMotion::Still, RootMotion::Travel];
        motions.sort_unstable();
        assert_eq!(
            motions,
            [RootMotion::Still, RootMotion::Travel, RootMotion::Whole]
        );
    }
}
