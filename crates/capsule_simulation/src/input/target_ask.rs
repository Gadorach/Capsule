use super::UnitCommand;

/// Another target a unit asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetAsk {
    /// The enemy after the one it aims at.
    Next,
    /// The enemy before the one it aims at.
    Previous,
    /// An ally, for as long as the button is down.
    Ally,
}

impl TargetAsk {
    /// What the buttons ask for when one of them has just been pressed.
    pub(super) const fn pressed(before: &UnitCommand, now: &UnitCommand) -> Option<Self> {
        if now.next_target && !before.next_target {
            Some(Self::Next)
        } else if now.previous_target && !before.previous_target {
            Some(Self::Previous)
        } else if now.ally_target && !before.ally_target {
            Some(Self::Ally)
        } else {
            None
        }
    }
}
