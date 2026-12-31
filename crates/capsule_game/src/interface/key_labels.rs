use winit::event::MouseButton;

use super::InterfaceTexts;
use crate::input::ControlSheet;
use crate::input::bindings::{BindingDevice, BoundKey, Control};

/// The names of the keys, as the player reads them on the device.
#[derive(Debug, Clone, Copy)]
pub struct KeyLabels<'a> {
    /// The texts.
    pub texts: &'a InterfaceTexts,
    /// The keys.
    pub sheet: ControlSheet<'a>,
}

impl KeyLabels<'_> {
    /// The name of a key of a device.
    pub fn key(&self, device: &BindingDevice, key: BoundKey) -> String {
        match (key, device) {
            (BoundKey::Key(key), _) => self.sheet.key_names.name(key),
            (BoundKey::Mouse(button), _) => self.mouse_button(button),
            (BoundKey::Button(button), BindingDevice::Gamepad(family)) => {
                self.sheet.bindings.gamepad.button_name(family, button)
            }
            (BoundKey::Button(button), BindingDevice::Keyboard) => format!("{button:?}"),
        }
    }

    /// The first key of a control on the device used last.
    pub fn control(&self, control: Control) -> Option<String> {
        let key = self.sheet.keys(control).first().copied()?;
        Some(self.key(self.sheet.device, key))
    }

    /// The name of a device.
    pub fn device<'a>(&'a self, device: &'a BindingDevice) -> &'a str {
        match device {
            BindingDevice::Keyboard => self.texts.interface("keyboard"),
            BindingDevice::Gamepad(family) => {
                let family = self.sheet.bindings.gamepad.families.get(family);
                family.map_or("", |family| &family.title)
            }
        }
    }

    fn mouse_button(&self, button: MouseButton) -> String {
        let name = match button {
            MouseButton::Left => "mouse_left",
            MouseButton::Right => "mouse_right",
            MouseButton::Middle => "mouse_middle",
            MouseButton::Back => "mouse_back",
            MouseButton::Forward => "mouse_forward",
            MouseButton::Other(number) => {
                return format!("{} {number}", self.texts.control("mouse_other"));
            }
        };
        self.texts.control(name).to_owned()
    }
}
