use gilrs::Button;
use serde::Deserialize;
use winit::event::MouseButton;
use winit::keyboard::KeyCode;

use super::{BindingDevice, BoundKey, Control, DeviceBindings, GamepadBindings, KeyTilt};

/// Keys and buttons.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ControlBindings {
    /// Keys, named by their place on a QWERTY keyboard.
    pub keyboard: DeviceBindings<KeyCode>,
    /// How they tilt the stick of the movements.
    pub key_tilt: KeyTilt,
    /// Buttons of the mouse.
    pub mouse: DeviceBindings<MouseButton>,
    /// Buttons and sticks.
    pub gamepad: GamepadBindings,
}

impl ControlBindings {
    /// The keys a control has on a device.
    pub fn keys(&self, device: &BindingDevice, control: Control) -> Vec<BoundKey> {
        match device {
            BindingDevice::Keyboard => {
                let keys = self.keyboard.keys(control).unwrap_or_default();
                let buttons = self.mouse.keys(control).unwrap_or_default();
                let keys = keys.iter().copied().map(BoundKey::Key);
                keys.chain(buttons.iter().copied().map(BoundKey::Mouse)).collect()
            }
            BindingDevice::Gamepad(family) => {
                let buttons = self.gamepad.of(family).keys(control);
                buttons.iter().copied().map(BoundKey::Button).collect()
            }
        }
    }

    /// The button of the controller of the original that does the same thing.
    pub fn original_button(&self, control: Control) -> Option<String> {
        let family = &self.gamepad.original_family;
        let button: Button = *self.gamepad.of(family).keys(control).first()?;
        Some(self.gamepad.button_name(family, button))
    }
}
