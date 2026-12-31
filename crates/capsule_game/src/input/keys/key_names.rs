use std::collections::HashMap;

use winit::keyboard::{Key, KeyCode};

/// Beginning of the names of the keys that have a letter or a digit.
const PLAIN_KEYS: [&str; 2] = ["Key", "Digit"];

/// What is written on the keys of the keyboard of the player.
#[derive(Debug, Clone, Default)]
pub struct KeyNames {
    /// The characters the keys have given.
    seen: HashMap<KeyCode, String>,
}

impl KeyNames {
    /// Learns the character of a key that has been pressed.
    pub fn learn(&mut self, key: KeyCode, meaning: &Key) {
        if let Key::Character(text) = meaning {
            self.seen.insert(key, text.to_uppercase());
        }
    }

    /// The name of a key, as the system or the last press tells it, or else as a QWERTY keyboard has it.
    pub fn name(&self, key: KeyCode) -> String {
        system_name(key)
            .or_else(|| self.seen.get(&key).cloned())
            .unwrap_or_else(|| usual_name(key))
    }
}

/// The name of a key on the keyboard layout in use.
#[cfg(windows)]
fn system_name(key: KeyCode) -> Option<String> {
    use winit::platform::scancode::PhysicalKeyExtScancode;

    /// First byte of the code of the keys that were added to the first keyboards.
    const EXTENDED: u8 = 0xe0;

    let code = u16::try_from(key.to_scancode()?).ok()?;
    let [kind, code] = code.to_be_bytes();
    let name = winsafe::GetKeyNameText(code, kind == EXTENDED, false).ok()?;
    (!name.trim().is_empty()).then_some(name)
}

/// The system does not tell the names of the keys before they are pressed.
#[cfg(not(windows))]
const fn system_name(_: KeyCode) -> Option<String> {
    None
}

fn usual_name(key: KeyCode) -> String {
    let name = format!("{key:?}");
    let plain = PLAIN_KEYS.iter().find_map(|kind| name.strip_prefix(kind));
    plain.map(str::to_owned).unwrap_or(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_usual_key_has_a_name() {
        let names = KeyNames::default();
        for key in [KeyCode::KeyA, KeyCode::ArrowUp, KeyCode::Space, KeyCode::Numpad8] {
            assert!(!names.name(key).trim().is_empty(), "{key:?}");
        }
        assert_ne!(names.name(KeyCode::ArrowUp), names.name(KeyCode::Numpad8));
        assert_eq!(usual_name(KeyCode::KeyA), "A");
        assert_eq!(usual_name(KeyCode::Digit1), "1");
        assert_eq!(usual_name(KeyCode::F11), "F11");
    }
}
