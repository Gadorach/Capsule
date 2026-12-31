use super::bindings::{BindingDevice, BoundKey, Control, ControlBindings, KeyPress};
use super::gamepad::AdapterTrouble;
use super::keys::KeyNames;

/// What the menus know of the keys of the players.
#[derive(Debug, Clone, Copy)]
pub struct ControlSheet<'a> {
    /// The keys.
    pub bindings: &'a ControlBindings,
    /// What is written on those of the keyboard.
    pub key_names: &'a KeyNames,
    /// The devices that are there.
    pub devices: &'a [BindingDevice],
    /// The device used last.
    pub device: &'a BindingDevice,
    /// Why the adapter of the controllers of the original cannot be used, if it is there.
    pub adapter_trouble: Option<AdapterTrouble>,
    /// The last key that has been pressed since the last picture.
    pub press: Option<&'a KeyPress>,
}

impl ControlSheet<'_> {
    /// The keys of a control on the device used last.
    pub fn keys(&self, control: Control) -> Vec<BoundKey> {
        self.bindings.keys(self.device, control)
    }
}
