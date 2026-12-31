use capsule_screen::input::ScreenButton;
use serde::Deserialize;

/// What a key or a button does besides the screens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BattleControl {
    /// Go away from the camera.
    Ahead,
    /// Go towards the camera.
    Back,
    /// Go to the left.
    Left,
    /// Go to the right.
    Right,
    /// Jump.
    Jump,
    /// Attack.
    Attack,
    /// Use the special attack.
    Special,
    /// Burst with the allies.
    Burst,
    /// Aim at the next enemy.
    NextTarget,
    /// Aim at the previous enemy.
    PreviousTarget,
    /// Aim at an ally for as long as it is held.
    AllyTarget,
    /// Call the chosen borg of the reserve.
    Exchange,
    /// Choose the next borg of the reserve.
    NextReserve,
    /// Choose the previous borg of the reserve.
    PreviousReserve,
    /// Open or close the menu.
    Menu,
    /// Cover the display, or go back to a window.
    FullScreen,
}

impl BattleControl {
    /// Every control with its name.
    pub const NAMES: [(&'static str, Self); 16] = [
        ("ahead", Self::Ahead),
        ("back", Self::Back),
        ("left", Self::Left),
        ("right", Self::Right),
        ("jump", Self::Jump),
        ("attack", Self::Attack),
        ("special", Self::Special),
        ("burst", Self::Burst),
        ("next_target", Self::NextTarget),
        ("previous_target", Self::PreviousTarget),
        ("ally_target", Self::AllyTarget),
        ("exchange", Self::Exchange),
        ("next_reserve", Self::NextReserve),
        ("previous_reserve", Self::PreviousReserve),
        ("menu", Self::Menu),
        ("full_screen", Self::FullScreen),
    ];
}

/// What a key or a button does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    /// Something of a battle or of the window.
    Battle(BattleControl),
    /// Something of the screens.
    Screen(ScreenButton),
}

impl Control {
    /// Its name in the file of the bindings.
    pub fn name(self) -> &'static str {
        match self {
            Self::Battle(control) => name_of(&BattleControl::NAMES, control),
            Self::Screen(button) => name_of(&ScreenButton::NAMES, button),
        }
    }

    /// The control of a name.
    pub fn named(name: &str) -> Option<Self> {
        Self::all().find(|control| control.name() == name)
    }

    /// Every control.
    pub fn all() -> impl Iterator<Item = Self> {
        let battle = BattleControl::NAMES.map(|(_, control)| Self::Battle(control));
        let screen = ScreenButton::NAMES.map(|(_, button)| Self::Screen(button));
        battle.into_iter().chain(screen)
    }

    /// Whether both can be asked at the same moment, so that a key cannot do both.
    pub fn is_rival_of(self, other: Self) -> bool {
        let is_everywhere = |control| {
            matches!(
                control,
                Self::Battle(BattleControl::Menu | BattleControl::FullScreen)
            )
        };
        if self == other {
            return false;
        }
        match (self, other) {
            (Self::Battle(_), Self::Battle(_)) => true,
            // The directions of the cross and the others are asked together, except where the stick moves a hand.
            (Self::Screen(button), Self::Screen(other)) => is_cross(button) == is_cross(other),
            _ => is_everywhere(self) || is_everywhere(other),
        }
    }
}

const fn is_cross(button: ScreenButton) -> bool {
    matches!(
        button,
        ScreenButton::CrossUp | ScreenButton::CrossDown | ScreenButton::CrossLeft | ScreenButton::CrossRight
    )
}

fn name_of<Named: PartialEq>(names: &[(&'static str, Named)], named: Named) -> &'static str {
    let mut names = names.iter();
    names
        .find(|(_, other)| *other == named)
        .map_or("", |(name, _)| name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_control_has_the_name_it_is_read_from() {
        #[derive(Deserialize)]
        struct Named {
            control: BattleControl,
        }
        for (name, control) in BattleControl::NAMES {
            let read: Named = toml::from_str(&format!("control = \"{name}\"")).expect("a control");
            assert_eq!(read.control, control);
            assert_eq!(Control::Battle(control).name(), name);
            assert_eq!(Control::named(name).map(Control::name), Some(name));
        }
        assert_eq!(Control::Screen(ScreenButton::CrossUp).name(), "cross_up");
    }

    #[test]
    fn a_key_can_do_something_in_a_battle_and_something_else_on_the_screens() {
        let jump = Control::Battle(BattleControl::Jump);
        let attack = Control::Battle(BattleControl::Attack);
        let menu = Control::Battle(BattleControl::Menu);
        let confirm = Control::Screen(ScreenButton::Confirm);
        assert!(jump.is_rival_of(attack) && !jump.is_rival_of(jump));
        assert!(!jump.is_rival_of(confirm) && menu.is_rival_of(confirm) && confirm.is_rival_of(menu));
        let up = Control::Screen(ScreenButton::Up);
        assert!(up.is_rival_of(confirm) && !up.is_rival_of(Control::Screen(ScreenButton::CrossUp)));
    }
}
