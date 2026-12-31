use super::script_engine::{BORG, COMMAND, INPUT, MEMORY, OWN, PROJECTILE, RULES, STAGE, UNIT};

/// What the assignments of a definition change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AssignmentSubject {
    /// The unit.
    Unit,
    /// Something the unit has shot.
    Projectile,
}

impl AssignmentSubject {
    /// Names the expressions can use.
    pub(super) fn names(self) -> impl Iterator<Item = &'static str> {
        let own: &[_] = match self {
            Self::Unit => &[],
            Self::Projectile => &[PROJECTILE, OWN, STAGE],
        };
        [UNIT, INPUT, COMMAND, BORG, RULES, MEMORY]
            .iter()
            .chain(own)
            .copied()
    }
}
