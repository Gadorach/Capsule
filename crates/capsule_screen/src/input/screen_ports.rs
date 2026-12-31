use serde::{Deserialize, Serialize};

use super::ScreenInput;

/// Controllers that can play at the same time.
pub const PORT_COUNT: usize = 16;

/// What each player does with a screen at one moment, a missing controller being nothing.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ScreenPorts([Option<ScreenInput>; PORT_COUNT]);

impl ScreenPorts {
    /// The controllers, in the order of the players, those after the last one being missing.
    #[must_use]
    pub fn new(ports: impl IntoIterator<Item = Option<ScreenInput>>) -> Self {
        let mut ports = ports.into_iter();
        Self(std::array::from_fn(|_| ports.next().flatten()))
    }

    /// What a player does, or nothing when the controller is missing.
    #[must_use]
    pub fn port(self, port: usize) -> Option<ScreenInput> {
        self.0.get(port).copied().flatten()
    }

    /// What all the players do, as if they were only one.
    #[must_use]
    pub fn together(self) -> ScreenInput {
        let ports = self.0.into_iter().flatten();
        ports.fold(ScreenInput::default(), ScreenInput::or)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::{ScreenButton, ScreenButtons};

    #[test]
    fn the_controllers_add_up() {
        let down = |button| Some(ScreenButtons::from_iter([button]).into());
        let ports = ScreenPorts::new([None, down(ScreenButton::Up), None, down(ScreenButton::Confirm)]);
        assert!(ports.port(0).is_none() && ports.port(PORT_COUNT).is_none());
        let second = ports.port(1).expect("a controller").buttons;
        assert!(!second.contains(ScreenButton::Confirm));
        let together = ports.together().buttons;
        assert!(together.contains(ScreenButton::Up) && together.contains(ScreenButton::Confirm));
    }
}
