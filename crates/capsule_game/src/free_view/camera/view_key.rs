use winit::keyboard::KeyCode;

/// What a key of the numeric keypad does to the view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewKey {
    /// Look from the front.
    Front,
    /// Look from the right.
    Right,
    /// Look from the top.
    Top,
    /// Look from the other side.
    Opposite,
    /// Take or leave the perspective.
    Flat,
    /// Show the whole of what is selected.
    Frame,
    /// Show everything.
    FrameAll,
    /// Turn to the left.
    TurnLeft,
    /// Turn to the right.
    TurnRight,
    /// Turn upwards.
    TurnUp,
    /// Turn downwards.
    TurnDown,
    /// Come closer.
    Closer,
    /// Go away.
    Farther,
}

impl ViewKey {
    /// What a key of the keypad does, or nothing for any other key.
    pub const fn of(key: KeyCode) -> Option<Self> {
        Some(match key {
            KeyCode::Numpad1 => Self::Front,
            KeyCode::Numpad3 => Self::Right,
            KeyCode::Numpad7 => Self::Top,
            KeyCode::Numpad9 => Self::Opposite,
            KeyCode::Numpad5 => Self::Flat,
            KeyCode::NumpadDecimal => Self::Frame,
            KeyCode::Numpad0 => Self::FrameAll,
            KeyCode::Numpad4 => Self::TurnLeft,
            KeyCode::Numpad6 => Self::TurnRight,
            KeyCode::Numpad8 => Self::TurnUp,
            KeyCode::Numpad2 => Self::TurnDown,
            KeyCode::NumpadAdd => Self::Closer,
            KeyCode::NumpadSubtract => Self::Farther,
            _ => return None,
        })
    }
}
