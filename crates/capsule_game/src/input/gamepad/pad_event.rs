use gilrs::Button;
use gilrs::ev::Code;

/// What happens to a gamepad.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PadEvent {
    /// It has been plugged.
    Connected,
    /// It has been unplugged.
    Disconnected,
    /// One of its buttons has moved.
    Moved {
        /// The button.
        button: Button,
        /// From 0 when it is free to 1 when it is down.
        position: f32,
        /// What the system calls it.
        code: Option<Code>,
    },
}
