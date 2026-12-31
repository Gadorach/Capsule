use serde::Deserialize;

use super::DeviceModel;

/// The adapters of the controllers of the original, which the system does not offer as gamepads.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AdapterBindings {
    /// The adapters.
    pub devices: Vec<DeviceModel>,
    /// How far a stick goes from its rest, in the units of the controllers.
    pub stick_reach: f32,
    /// How far a trigger goes from its rest, in the units of the controllers.
    pub trigger_reach: f32,
}
