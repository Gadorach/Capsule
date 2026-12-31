//! What the gamepads need through USB when the system does not do it.

mod usb_device;
mod usb_error;
mod wake_caller;

pub use usb_device::{claim, find, open_endpoint};
pub use usb_error::UsbError;
pub use wake_caller::WakeCaller;
