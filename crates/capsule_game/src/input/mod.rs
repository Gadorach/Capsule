//! What the player asks for, with a keyboard or a gamepad.

pub mod bindings;
mod control_ports;
mod control_sheet;
mod control_state;
mod controls;
mod device_ports;
mod gamepad;
mod keys;
mod menu_presses;
mod rumble;

use capsule_screen::input::tilted;
pub use control_ports::ControlPorts;
pub use control_sheet::ControlSheet;
pub use control_state::ControlState;
use control_state::VIEW;
pub use controls::Controls;
pub use gamepad::AdapterTrouble;
pub use keys::KeyNames;
use menu_presses::MenuPresses;
pub use rumble::RumblePlayer;
