use std::collections::HashSet;

use gilrs::Button;
use glam::Vec2;

use super::super::bindings::{GamepadBindings, TriggerTravel};
use super::super::{ControlState, VIEW, tilted};
use super::{Motor, TriggerPress};

/// Where the sticks of a gamepad are, X to the right and Y ahead, each axis from -1 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Sticks {
    /// The stick of the movements.
    pub movement: Vec2,
    /// The stick of the view.
    pub view: Vec2,
}

/// A gamepad and what is down on it.
#[derive(Debug, Default)]
pub struct Pad {
    /// Its family in the bindings.
    pub family: String,
    /// What makes it vibrate, if it can.
    pub motor: Option<Motor>,
    held: HashSet<Button>,
    /// The buttons that are down for something else, until they are released.
    spent: HashSet<Button>,
    left_trigger: TriggerPress,
    right_trigger: TriggerPress,
}

impl Pad {
    /// A gamepad with nothing down.
    pub fn new(family: String, motor: Option<Motor>) -> Self {
        Self {
            family,
            motor,
            ..Self::default()
        }
    }

    /// Follows a button, from 0 when it is free to 1 when it is down, and tells whether it has just been pressed.
    pub fn follow(&mut self, travel: TriggerTravel, button: Button, position: f32) -> bool {
        let is_down = match button {
            Button::LeftTrigger2 => self.left_trigger.follow(travel, position),
            Button::RightTrigger2 => self.right_trigger.follow(travel, position),
            _ => position >= travel.press,
        };
        if is_down {
            self.held.insert(button)
        } else {
            self.held.remove(&button);
            self.spent.remove(&button);
            false
        }
    }

    /// Forgets the buttons that are down until they are pressed again.
    pub fn release(&mut self) {
        self.spent.clone_from(&self.held);
    }

    /// What the player asks for with it.
    pub fn state(&self, bindings: &GamepadBindings, sticks: Sticks) -> ControlState {
        let buttons = bindings.of(&self.family);
        let state = ControlState::of_keys(|control| {
            let mut keys = buttons.keys(control).iter();
            keys.any(|button| self.held.contains(button) && !self.spent.contains(button))
        });
        let of_sticks = ControlState {
            stick: bindings.stick.apply(sticks.movement),
            buttons: tilted(bindings.stick.apply(sticks.view), VIEW),
            ..ControlState::default()
        };
        of_sticks.or(state)
    }
}

#[cfg(test)]
mod tests {
    use capsule_screen::input::ScreenButton;

    use super::*;
    use crate::input::bindings::ControlBindings;

    fn bindings() -> GamepadBindings {
        let text = include_str!("../../../../../content/controls.toml");
        let bindings: ControlBindings = toml::from_str(text).expect("the bindings of the game");
        bindings.gamepad
    }

    fn pad(family: &str) -> Pad {
        Pad::new(family.to_owned(), None)
    }

    #[test]
    fn each_family_attacks_with_the_button_that_has_the_name_of_the_one_of_the_original() {
        let bindings = bindings();
        for (family, button) in [
            ("xbox", Button::East),
            ("gamecube", Button::West),
            ("gamecube_adapter", Button::East),
            ("switch", Button::South),
        ] {
            let mut pad = pad(family);
            assert!(pad.follow(bindings.trigger, button, 1.0));
            assert!(!pad.follow(bindings.trigger, button, 1.0), "it was already down");
            let state = pad.state(&bindings, Sticks::default());
            assert!(state.attack && !state.jump, "{family}");
            pad.follow(bindings.trigger, button, 0.0);
            assert_eq!(pad.state(&bindings, Sticks::default()), ControlState::default());
        }
    }

    #[test]
    fn each_button_does_in_a_battle_what_it_does_on_the_screens() {
        let bindings = bindings();
        for family in ["xbox", "playstation", "switch", "gamecube", "gamecube_adapter"] {
            for button in [Button::South, Button::East, Button::West, Button::North] {
                let mut pad = pad(family);
                pad.follow(bindings.trigger, button, 1.0);
                let state = pad.state(&bindings, Sticks::default());
                let on_screens = [
                    ScreenButton::Confirm,
                    ScreenButton::Cancel,
                    ScreenButton::Extra,
                    ScreenButton::Other,
                ];
                let on_screens = on_screens.map(|button| state.buttons.contains(button));
                let in_battle = [state.jump, state.attack, state.special, state.burst];
                assert_eq!(in_battle, on_screens, "{family} {button:?}");
                assert_eq!(in_battle.into_iter().filter(|done| *done).count(), 1);
            }
        }
    }

    #[test]
    fn a_button_that_closes_the_menu_does_nothing_in_the_battle() {
        let bindings = bindings();
        let mut pad = pad("xbox");
        pad.follow(bindings.trigger, Button::East, 1.0);
        pad.release();
        assert!(!pad.state(&bindings, Sticks::default()).attack);
        pad.follow(bindings.trigger, Button::East, 0.0);
        pad.follow(bindings.trigger, Button::East, 1.0);
        assert!(pad.state(&bindings, Sticks::default()).attack);
    }

    #[test]
    fn a_half_pressed_trigger_and_the_sticks_count() {
        let bindings = bindings();
        let mut pad = pad("xbox");
        assert!(pad.follow(bindings.trigger, Button::RightTrigger2, 0.4));
        let sticks = Sticks {
            movement: Vec2::new(0.05, 1.0),
            view: Vec2::new(-1.0, 0.0),
        };
        let state = pad.state(&bindings, sticks);
        assert!(state.next_target && state.buttons.contains(ScreenButton::ViewLeft));
        assert_eq!(state.stick, Vec2::Y);
    }
}
