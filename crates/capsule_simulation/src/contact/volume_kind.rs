use capsule_content::definition::borg::combat::Shape;

/// What decides which volumes meet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum VolumeKind {
    /// A sphere or a capsule, which meets everything.
    Round,
    /// A flat surface.
    Flat,
    /// A box or a cylinder.
    Hard,
}

impl VolumeKind {
    pub(super) const fn of(shape: &Shape) -> Self {
        match shape {
            Shape::Sphere { .. } | Shape::Capsule { .. } => Self::Round,
            Shape::Quad { .. } => Self::Flat,
            Shape::Box { .. } | Shape::Cylinder { .. } => Self::Hard,
        }
    }

    /// Whether one of them strikes the other: two hard volumes go through each other.
    pub(super) const fn meets(self, other: Self) -> bool {
        !matches!((self, other), (Self::Hard, Self::Hard))
    }

    /// Whether they push each other: one of them is round.
    pub(super) const fn pushes(self, other: Self) -> bool {
        matches!((self, other), (Self::Round, _) | (_, Self::Round))
    }
}

#[cfg(test)]
mod tests {
    use super::VolumeKind::{self, Flat, Hard, Round};

    #[test]
    fn only_round_volumes_push_the_others() {
        let kinds = [Round, Flat, Hard];
        let pairs = |rule: fn(VolumeKind, VolumeKind) -> bool| {
            kinds.map(|first| kinds.map(|second| rule(first, second)))
        };
        let (push, meet) = (pairs(VolumeKind::pushes), pairs(VolumeKind::meets));
        assert_eq!(push, [[true; 3], [true, false, false], [true, false, false]]);
        assert_eq!(meet, [[true; 3], [true; 3], [true, true, false]]);
    }
}
