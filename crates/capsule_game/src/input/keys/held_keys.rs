use std::time::Instant;

use super::super::ControlState;
use super::super::bindings::{BattleControl, BindingDevice, BoundKey, Control, ControlBindings, KeyTilt};

/// Controls that tilt the stick of the movements.
const TILTING: [BattleControl; 4] = [
    BattleControl::Ahead,
    BattleControl::Back,
    BattleControl::Left,
    BattleControl::Right,
];

/// A key or a button that is down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct HeldKey {
    key: BoundKey,
    since: Instant,
    /// Whether the same key was down a short time before.
    is_second: bool,
}

/// The keys of the keyboard and the buttons of the mouse that are down.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HeldKeys {
    down: Vec<HeldKey>,
    /// The last key that was pressed, and when, unless it was the second press of a push.
    last: Option<(BoundKey, Instant)>,
}

impl HeldKeys {
    /// Follows a key or a button; one of a gamepad is none of them.
    pub fn follow(&mut self, key: BoundKey, is_down: bool, now: Instant, tilt: &KeyTilt) {
        if matches!(key, BoundKey::Button(_)) {
            return;
        }
        if !is_down {
            self.down.retain(|held| held.key != key);
            return;
        }
        // The keyboard repeats the press of a key that stays down.
        if self.is_down(key) {
            return;
        }
        let is_second = self
            .last
            .is_some_and(|(last, since)| last == key && seconds(since, now) <= tilt.push_seconds);
        self.last = (!is_second).then_some((key, now));
        self.down.push(HeldKey {
            key,
            since: now,
            is_second,
        });
    }

    /// Forgets everything.
    pub fn release(&mut self) {
        *self = Self::default();
    }

    /// What the player asks for with them.
    pub fn state(&self, bindings: &ControlBindings, now: Instant) -> ControlState {
        let keys = |control| bindings.keys(&BindingDevice::Keyboard, control);
        let state = ControlState::of_keys(|control| keys(control).into_iter().any(|key| self.is_down(key)));
        let tilt = &bindings.key_tilt;
        let tilting = TILTING.map(|control| keys(Control::Battle(control))).concat();
        let is_full = self.down.iter().any(|held| {
            tilting.contains(&held.key) && (held.is_second || seconds(held.since, now) >= tilt.seconds)
        });
        ControlState {
            stick: if is_full {
                state.stick
            } else {
                state.stick * tilt.first
            },
            ..state
        }
    }

    fn is_down(&self, key: BoundKey) -> bool {
        self.down.iter().any(|held| held.key == key)
    }
}

/// Seconds between two moments, or none when the second one comes first.
fn seconds(from: Instant, to: Instant) -> f32 {
    to.saturating_duration_since(from).as_secs_f32()
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::time::Duration;

    use winit::keyboard::KeyCode;

    use super::*;

    const AHEAD: BoundKey = BoundKey::Key(KeyCode::KeyW);
    const RIGHT: BoundKey = BoundKey::Key(KeyCode::KeyD);

    fn bindings() -> ControlBindings {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/controls.toml");
        let text = std::fs::read_to_string(path).expect("the file of the game");
        toml::from_str(&text).expect("valid keys")
    }

    /// Tilts of the stick at the given milliseconds, after presses and releases at others.
    fn tilts(events: &[(BoundKey, bool, u64)], moments: &[u64]) -> Vec<f32> {
        let bindings = bindings();
        let start = Instant::now();
        let at = |moment: u64| start + Duration::from_millis(moment);
        let tilts = moments.iter().map(|moment| {
            let mut keys = HeldKeys::default();
            for (key, is_down, time) in events.iter().filter(|(_, _, time)| time <= moment) {
                keys.follow(*key, *is_down, at(*time), &bindings.key_tilt);
            }
            keys.state(&bindings, at(*moment)).stick.length()
        });
        tilts.collect()
    }

    #[test]
    fn a_key_tilts_the_stick_little_by_little() {
        let presses = [(AHEAD, true, 0), (AHEAD, true, 90)];
        assert_eq!(tilts(&presses, &[0, 50, 150]), [0.6, 0.6, 1.0]);
    }

    #[test]
    fn a_key_pressed_twice_pushes_the_stick_at_once() {
        let presses = [(AHEAD, true, 0), (AHEAD, false, 80), (AHEAD, true, 160)];
        assert_eq!(tilts(&presses, &[0, 100, 160]), [0.6, 0.0, 1.0]);
        let slow = [(AHEAD, true, 0), (AHEAD, false, 80), (AHEAD, true, 900)];
        assert_eq!(tilts(&slow, &[900]), [0.6]);
        let other = [(AHEAD, true, 0), (AHEAD, false, 80), (RIGHT, true, 160)];
        assert_eq!(tilts(&other, &[160]), [0.6]);
    }

    #[test]
    fn a_third_press_starts_again() {
        let mut presses = Vec::new();
        for press in 0..3 {
            presses.extend([(AHEAD, true, press * 100), (AHEAD, false, press * 100 + 50)]);
        }
        assert_eq!(tilts(&presses, &[0, 100, 200]), [0.6, 1.0, 0.6]);
    }
}
