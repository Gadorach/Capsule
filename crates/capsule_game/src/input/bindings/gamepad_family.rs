use std::collections::HashMap;

use gilrs::Button;
use serde::Deserialize;

use super::{DeviceBindings, DeviceModel};

/// Gamepads whose buttons have the same names and the same places.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct GamepadFamily {
    /// Its name.
    pub title: String,
    /// The gamepads.
    #[serde(default)]
    pub devices: Vec<DeviceModel>,
    /// What is written on the buttons.
    #[serde(default)]
    pub names: HashMap<Button, String>,
    /// What their buttons do, when it is not what the others do.
    #[serde(flatten)]
    pub bindings: DeviceBindings<Button>,
}
