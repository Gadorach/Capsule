use capsule_screen::input::ScreenButton;

use super::{BattleControl, Control};

/// The controls of a battle.
const BATTLE: [BattleControl; 14] = [
    BattleControl::Ahead,
    BattleControl::Back,
    BattleControl::Left,
    BattleControl::Right,
    BattleControl::Jump,
    BattleControl::Attack,
    BattleControl::Special,
    BattleControl::Burst,
    BattleControl::NextTarget,
    BattleControl::PreviousTarget,
    BattleControl::AllyTarget,
    BattleControl::Exchange,
    BattleControl::NextReserve,
    BattleControl::PreviousReserve,
];
/// The controls that are always there.
const WINDOW: [BattleControl; 2] = [BattleControl::Menu, BattleControl::FullScreen];

/// When some controls can be asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlMoment {
    /// In a battle.
    Battle,
    /// On the screens.
    Screens,
    /// At any time.
    Window,
}

impl ControlMoment {
    /// Every moment, in the order the player reads them.
    pub const ALL: [Self; 3] = [Self::Battle, Self::Screens, Self::Window];

    /// Its name among the texts of the menus.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Battle => "battle",
            Self::Screens => "screens",
            Self::Window => "window",
        }
    }

    /// Its controls, in the order the player reads them.
    pub fn controls(self) -> Vec<Control> {
        match self {
            Self::Battle => BATTLE.map(Control::Battle).to_vec(),
            Self::Screens => ScreenButton::NAMES
                .map(|(_, button)| Control::Screen(button))
                .to_vec(),
            Self::Window => WINDOW.map(Control::Battle).to_vec(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_control_has_one_moment() {
        let read = ControlMoment::ALL.map(ControlMoment::controls).concat();
        assert_eq!(read.len(), Control::all().count());
        assert!(Control::all().all(|control| read.contains(&control)));
    }
}
