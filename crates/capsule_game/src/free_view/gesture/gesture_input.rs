use capsule_modelling::transform::{GestureConstraint, NumberEntry};
use egui::{Event, Key, PointerButton, Ui};

/// Keys that keep a gesture to an axis.
const AXIS_KEYS: [(Key, usize); 3] = [(Key::X, 0), (Key::Y, 1), (Key::Z, 2)];

/// What the player has done to a gesture since the last picture, besides moving the mouse.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GestureInput {
    /// What it is kept to, one after the other.
    pub constraints: Vec<GestureConstraint>,
    /// Whether the wheel has turned.
    pub has_scrolled: bool,
    /// Whether it is over, and kept.
    pub is_done: bool,
    /// Whether it is over, and lost.
    pub is_left: bool,
}

impl GestureInput {
    /// Takes the keys and the buttons of the mouse, what is typed going to `number`.
    pub fn take(ui: &Ui, number: &mut NumberEntry) -> Self {
        let modifiers = ui.input(|input| input.modifiers);
        let events = ui.input_mut(|input| std::mem::take(&mut input.events));
        let mut taken = Self::default();
        for event in &events {
            match event {
                Event::Text(text) => {
                    for letter in text.chars() {
                        number.write(letter);
                    }
                }
                Event::Key {
                    key, pressed: true, ..
                } => match key {
                    Key::Enter | Key::Space => taken.is_done = true,
                    Key::Escape => taken.is_left = true,
                    Key::Backspace => _ = number.erase(),
                    key => {
                        if let Some((_, axis)) = AXIS_KEYS.iter().find(|(own, _)| own == key) {
                            taken.constraints.push(if modifiers.shift {
                                GestureConstraint::Plane(*axis)
                            } else {
                                GestureConstraint::Axis(*axis)
                            });
                        }
                    }
                },
                Event::PointerButton {
                    button,
                    pressed: true,
                    ..
                } => match button {
                    PointerButton::Primary => taken.is_done = true,
                    PointerButton::Secondary => taken.is_left = true,
                    _ => {}
                },
                Event::MouseWheel { .. } => taken.has_scrolled = true,
                _ => {}
            }
        }
        taken
    }
}

#[cfg(test)]
mod tests {
    use egui::{Context, Modifiers, RawInput};

    use super::*;

    #[test]
    fn the_keys_are_taken_by_the_gesture() {
        let key = |key: Key| Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        let input = RawInput {
            events: vec![key(Key::X), Event::Text("2".to_owned()), key(Key::Enter)],
            ..RawInput::default()
        };
        let mut number = NumberEntry::default();
        let mut taken = Vec::new();
        let mut shown = Context::default().run_ui(input, |ui| {
            taken.push(GestureInput::take(ui, &mut number));
        });
        shown.textures_delta.clear();
        let expected = GestureInput {
            constraints: vec![GestureConstraint::Axis(0)],
            is_done: true,
            ..GestureInput::default()
        };
        assert_eq!(taken[0], expected);
        assert_eq!(number.value(), Some(2.0));
    }
}
