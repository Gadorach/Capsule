//! The gamepads.

mod adapter;
mod gamepads;
mod motor;
mod pad;
mod pad_event;
mod pad_id;
mod trigger_press;
mod usb;

use adapter::AdapterPads;
pub use adapter::AdapterTrouble;
pub use gamepads::Gamepads;
pub use motor::Motor;
pub use pad::Pad;
use pad_event::PadEvent;
use pad_id::PadId;
pub use trigger_press::TriggerPress;
