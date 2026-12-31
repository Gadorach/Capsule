use gilrs::Button;
use serde::Serialize;
use winit::event::MouseButton;
use winit::keyboard::KeyCode;

use super::{BattleControl, Control};

/// Name of the keyboard and the mouse, beside those of the families of gamepads.
const KEYBOARD: &str = "keyboard";
/// Key that keeps a place as it is.
const GIVE_UP: BoundKey = BoundKey::Key(KeyCode::Escape);

/// What the player has in hand.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BindingDevice {
    /// The keyboard and the mouse.
    Keyboard,
    /// The gamepads of a family.
    Gamepad(String),
}

impl BindingDevice {
    /// Its name in the file of the bindings.
    pub fn id(&self) -> &str {
        match self {
            Self::Keyboard => KEYBOARD,
            Self::Gamepad(family) => family,
        }
    }
}

/// A key the player can choose.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum BoundKey {
    /// A key of the keyboard.
    Key(KeyCode),
    /// A button of the mouse.
    Mouse(MouseButton),
    /// A button of a gamepad.
    Button(Button),
}

/// A key that has just been pressed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyPress {
    /// What it is on.
    pub device: BindingDevice,
    /// The key.
    pub key: BoundKey,
}

/// A key among those of a control.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BindingPlace {
    /// What the key is on.
    pub device: BindingDevice,
    /// What it does.
    pub control: Control,
    /// The key, or nothing for one more.
    pub key: Option<BoundKey>,
}

impl BindingPlace {
    /// Whether a key leaves the place as it is, which the one that opens the menu cannot do for itself.
    pub fn is_kept_by(&self, key: BoundKey) -> bool {
        key == GIVE_UP && self.control != Control::Battle(BattleControl::Menu)
    }
}

/// What the player changes of the keys.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BindingChange {
    /// Put another key in a place, or none.
    /// A control of the same moments that had it takes the one of the place.
    Bind {
        /// The place.
        place: BindingPlace,
        /// The key.
        key: Option<BoundKey>,
    },
    /// Go back to the usual keys of a device.
    Reset(BindingDevice),
}
