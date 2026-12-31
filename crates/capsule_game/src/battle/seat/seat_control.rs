use std::ops::Range;

use capsule_screen::input::PORT_COUNT;

use crate::input::{ControlPorts, ControlState};

/// Who plays from a view of a battle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SeatControl {
    /// All the controllers, as if they were only one.
    Anyone,
    /// The controller of a player.
    Port(usize),
    /// Nobody.
    Nobody,
}

impl SeatControl {
    /// What is asked for from the view.
    pub fn state(self, controls: &ControlPorts) -> ControlState {
        match self {
            Self::Anyone => controls.together(),
            Self::Port(port) => controls.port(port),
            Self::Nobody => ControlState::default(),
        }
    }

    /// The controllers that play from the view.
    pub fn ports(self) -> Range<usize> {
        match self {
            Self::Anyone => 0..PORT_COUNT,
            Self::Port(port) => port..port + 1,
            Self::Nobody => 0..0,
        }
    }

    /// The controller, when there is only one.
    pub const fn port(self) -> Option<usize> {
        match self {
            Self::Port(port) => Some(port),
            Self::Anyone | Self::Nobody => None,
        }
    }
}

impl From<Option<usize>> for SeatControl {
    /// The controller that plays the borgs of a player, any of them when nothing is said.
    fn from(port: Option<usize>) -> Self {
        port.map_or(Self::Anyone, Self::Port)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_view_hears_its_own_controller() {
        let mut controls = ControlPorts::default();
        controls.plug(2).expect("a port").jump = true;
        assert!(SeatControl::Port(2).state(&controls).jump);
        assert!(SeatControl::Anyone.state(&controls).jump);
        assert!(!SeatControl::Port(0).state(&controls).jump);
        assert!(!SeatControl::Nobody.state(&controls).jump);
        assert_eq!(SeatControl::from(Some(1)).port(), Some(1));
        assert_eq!(SeatControl::from(Some(1)).ports(), 1..2);
        assert_eq!(SeatControl::Anyone.ports().len(), PORT_COUNT);
        assert!(SeatControl::Nobody.ports().is_empty());
        assert_eq!(SeatControl::from(None), SeatControl::Anyone);
    }
}
