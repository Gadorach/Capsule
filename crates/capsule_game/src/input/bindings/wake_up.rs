use serde::Deserialize;

use super::DeviceModel;

/// What gamepads wait for before they tell anything.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WakeUp {
    /// The gamepads.
    pub devices: Vec<DeviceModel>,
    /// Their USB interface that listens.
    pub interface: u8,
    /// What it is told, in this order.
    pub messages: Vec<Vec<u8>>,
}
