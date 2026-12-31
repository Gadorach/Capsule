use glam::Vec2;

use crate::angle::Heading;

/// State of the controls of a unit during a tick.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct UnitCommand {
    /// Tilt of the stick, X to the right and Y ahead, of length 1 at most.
    pub stick: Vec2,
    /// Direction the player looks at, which the stick is relative to.
    pub view: Heading,
    /// Whether the jump button is down.
    pub jump: bool,
    /// Whether the attack button is down.
    pub attack: bool,
    /// Whether the button of the special attack is down.
    pub special: bool,
    /// Whether the burst button is held.
    pub burst: bool,
    /// Whether the button that aims at the next enemy is down.
    pub next_target: bool,
    /// Whether the button that aims at the previous enemy is down.
    pub previous_target: bool,
    /// Whether the button that aims at an ally is down.
    pub ally_target: bool,
    /// Whether the button that calls the chosen borg of the reserve is down.
    pub exchange: bool,
    /// Whether the button that chooses the next borg of the reserve is down.
    pub next_reserve: bool,
    /// Whether the button that chooses the previous borg of the reserve is down.
    pub previous_reserve: bool,
    /// Whether the three buttons of the targets do nothing for now.
    pub keeps_target: bool,
}

impl AsRef<Self> for UnitCommand {
    fn as_ref(&self) -> &Self {
        self
    }
}

impl AsMut<Self> for UnitCommand {
    fn as_mut(&mut self) -> &mut Self {
        self
    }
}
