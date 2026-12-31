use std::collections::BTreeMap;

use gilrs::{Axis, Button};
use glam::Vec2;
use serde::Deserialize;

use super::{AdapterBindings, Control, DeviceBindings, GamepadFamily, WakeUp};

/// Buttons and sticks of the gamepads.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct GamepadBindings {
    /// Go to the sides.
    pub side_axis: Axis,
    /// Go away from the camera or towards it.
    pub ahead_axis: Axis,
    /// Look from the sides on the screens.
    pub turn_axis: Axis,
    /// Look from higher or lower on the screens.
    pub tilt_axis: Axis,
    /// What the stick of the movements gives.
    pub stick: StickZone,
    /// When the triggers count as buttons.
    pub trigger: TriggerTravel,
    /// Strength of the vibration, from 0 to 1.
    pub vibration: f32,
    /// Layouts of the gamepads the game does not know, as lines of the `SDL_GameControllerDB`.
    pub layouts: Vec<String>,
    /// Adapters of the controllers of the original.
    pub adapter: AdapterBindings,
    /// Gamepads that say nothing before they are asked to.
    #[serde(default)]
    pub wake_ups: Vec<WakeUp>,
    /// Family of the gamepads no other one has.
    pub usual_family: String,
    /// Family of the controllers of the original.
    pub original_family: String,
    /// What the gamepads of each family have of their own.
    pub families: BTreeMap<String, GamepadFamily>,
    /// What the buttons do.
    #[serde(flatten)]
    pub buttons: DeviceBindings<Button>,
}

/// The part of the tilt of a stick that counts, as shares of the farthest one.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StickZone {
    /// Tilt of an axis under which it is still.
    pub dead_zone: f32,
    /// Tilt of an axis from which it does not go farther.
    pub full_tilt: f32,
    /// What each axis gives when the stick is as far as it goes between two of them, from 0 to 1.
    pub diagonal: f32,
}

/// How far a trigger moves before it counts as a button, as shares of its whole travel.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TriggerTravel {
    /// Travel from its rest that presses it.
    pub press: f32,
    /// Travel from which its rest follows it, so that it is released as soon as it goes back.
    pub follow: f32,
}

/// What the buttons of one gamepad do.
#[derive(Debug, Clone, Copy)]
pub struct PadBindings<'a> {
    usual: &'a DeviceBindings<Button>,
    own: Option<&'a DeviceBindings<Button>>,
}

impl GamepadBindings {
    /// Family of a gamepad, from the numbers of its maker and of its model.
    pub fn family(&self, maker: Option<u16>, model: Option<u16>) -> &str {
        let likely = self.families.iter().filter_map(|(name, family)| {
            let devices = family.devices.iter();
            let likeness = devices.filter_map(|device| device.likeness(maker, model)).max()?;
            Some((likeness, name))
        });
        likely
            .max_by_key(|(likeness, _)| *likeness)
            .map_or(&self.usual_family, |(_, name)| name)
    }

    /// What the buttons of the gamepads of a family do.
    pub fn of(&self, family: &str) -> PadBindings<'_> {
        PadBindings {
            usual: &self.buttons,
            own: self.families.get(family).map(|family| &family.bindings),
        }
    }

    /// What is written on a button of the gamepads of a family.
    pub fn button_name(&self, family: &str, button: Button) -> String {
        [family, &self.usual_family]
            .into_iter()
            .find_map(|family| self.families.get(family)?.names.get(&button))
            .cloned()
            .unwrap_or_else(|| format!("{button:?}"))
    }
}

impl<'a> PadBindings<'a> {
    /// The buttons of a control.
    pub fn keys(self, control: Control) -> &'a [Button] {
        let own = self.own.and_then(|own| own.keys(control));
        own.or_else(|| self.usual.keys(control)).unwrap_or_default()
    }
}

impl StickZone {
    /// What a stick gives, each axis from -1 to 1 and the corners being cut.
    pub fn apply(&self, tilt: Vec2) -> Vec2 {
        let travel = (self.full_tilt - self.dead_zone).max(f32::EPSILON);
        let given = ((tilt.abs() - self.dead_zone) / travel).max(Vec2::ZERO);
        // On the edge between an axis and its corner, this sum is the diagonal.
        let (most, least) = (given.max_element(), given.min_element());
        let reach = self.diagonal * most + (1.0 - self.diagonal) * least;
        let share = if reach > self.diagonal {
            self.diagonal / reach
        } else {
            1.0
        };
        (given * share).copysign(tilt)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ZONE: StickZone = StickZone {
        dead_zone: 0.2,
        full_tilt: 0.8,
        diagonal: 0.6,
    };

    #[test]
    fn a_stick_rests_then_reaches_its_edge() {
        let near = |given: Vec2, expected: Vec2| assert!(given.abs_diff_eq(expected, 1e-5), "{given}");
        near(ZONE.apply(Vec2::new(0.1, -0.2)), Vec2::ZERO);
        near(ZONE.apply(Vec2::new(0.5, 0.1)), Vec2::new(0.5, 0.0));
        near(ZONE.apply(Vec2::new(0.0, -1.0)), Vec2::NEG_Y);
        near(ZONE.apply(Vec2::new(-0.8, 0.8)), Vec2::new(-0.6, 0.6));
        near(ZONE.apply(Vec2::new(0.35, 0.35)), Vec2::splat(0.25));
    }
}
