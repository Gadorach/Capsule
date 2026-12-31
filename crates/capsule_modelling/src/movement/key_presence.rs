/// Whether something has keys around a frame of a movement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyPresence {
    /// It has none.
    None,
    /// It has some at other frames.
    Elsewhere,
    /// It has one at the frame.
    Here,
}
