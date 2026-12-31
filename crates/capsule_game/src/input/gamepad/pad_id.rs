use gilrs::GamepadId;

/// Which gamepad it is, wherever it comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PadId {
    /// A gamepad the system offers.
    System(GamepadId),
    /// A controller of the original, by its place on the adapter.
    Adapter(usize),
}
