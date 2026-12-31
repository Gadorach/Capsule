//! Which key and which button does what.

mod adapter_bindings;
mod binding_place;
mod bindings_error;
mod bindings_file;
mod control;
mod control_bindings;
mod control_moment;
mod device_bindings;
mod device_model;
mod gamepad_bindings;
mod gamepad_family;
mod key_tilt;
mod wake_up;

pub use adapter_bindings::AdapterBindings;
pub use binding_place::{BindingChange, BindingDevice, BindingPlace, BoundKey, KeyPress};
pub use bindings_error::BindingsError;
pub use bindings_file::BindingsFile;
pub use control::{BattleControl, Control};
pub use control_bindings::ControlBindings;
pub use control_moment::ControlMoment;
pub use device_bindings::DeviceBindings;
pub use device_model::DeviceModel;
pub use gamepad_bindings::{GamepadBindings, TriggerTravel};
pub use gamepad_family::GamepadFamily;
pub use key_tilt::KeyTilt;
pub use wake_up::WakeUp;
