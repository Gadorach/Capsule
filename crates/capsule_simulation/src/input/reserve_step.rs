use super::UnitCommand;

/// Which borg of the reserve a player chooses to come next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReserveStep {
    /// The one after the current choice in the squad.
    Next,
    /// The one before it.
    Previous,
}

impl ReserveStep {
    /// What the buttons ask for when one of them has just been pressed.
    pub(super) const fn pressed(before: &UnitCommand, now: &UnitCommand) -> Option<Self> {
        if now.next_reserve && !before.next_reserve {
            Some(Self::Next)
        } else if now.previous_reserve && !before.previous_reserve {
            Some(Self::Previous)
        } else {
            None
        }
    }
}
