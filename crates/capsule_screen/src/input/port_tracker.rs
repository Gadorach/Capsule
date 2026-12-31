use glam::Vec2;

use super::{ButtonTracker, PORT_COUNT, ScreenPorts};

/// Follows every controller, one by one and together.
#[derive(Debug, Clone, Default)]
pub struct PortTracker {
    held: ScreenPorts,
    together: ButtonTracker,
    ports: [Option<ButtonTracker>; PORT_COUNT],
}

impl PortTracker {
    /// Counts the buttons that are already down as held.
    pub fn new(held: ScreenPorts) -> Self {
        Self {
            held,
            together: ButtonTracker::new(held.together().buttons),
            ports: std::array::from_fn(|port| {
                let input = held.port(port)?;
                Some(ButtonTracker::new(input.buttons))
            }),
        }
    }

    /// Follows the controllers for one tick.
    pub fn advance(&mut self, held: ScreenPorts) {
        self.held = held;
        self.together.advance(held.together().buttons);
        for (port, tracker) in self.ports.iter_mut().enumerate() {
            match (held.port(port), &mut *tracker) {
                (Some(input), Some(tracker)) => tracker.advance(input.buttons),
                (Some(input), None) => *tracker = Some(ButtonTracker::new(input.buttons)),
                (None, _) => *tracker = None,
            }
        }
    }

    /// The buttons of the controllers as if they were only one.
    pub const fn together(&self) -> &ButtonTracker {
        &self.together
    }

    /// The buttons of a controller, or nothing when it is missing.
    pub fn port(&self, port: usize) -> Option<&ButtonTracker> {
        self.ports.get(port)?.as_ref()
    }

    /// Tilt of the stick, whoever tilts it, X to the right and Y upwards.
    pub fn stick(&self) -> Vec2 {
        self.held.together().stick
    }

    /// Tilt of the stick of a controller, a missing one being upright.
    pub fn stick_of(&self, port: usize) -> Vec2 {
        self.held.port(port).unwrap_or_default().stick
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::{ScreenButton, ScreenButtons, ScreenInput};

    #[test]
    fn a_controller_only_answers_for_itself() {
        let confirm = || Some(ScreenButtons::from_iter([ScreenButton::Confirm]).into());
        let idle = Some(ScreenInput::default());
        let mut tracker = PortTracker::new(ScreenPorts::new([idle, idle, None, None]));
        tracker.advance(ScreenPorts::new([idle, confirm(), None, confirm()]));
        let presses = |port: usize| {
            let port = tracker.port(port);
            port.map(|port| port.is_pressed(ScreenButton::Confirm))
        };
        // What is down on a controller that has just come is held, not pressed.
        assert_eq!(
            [0, 1, 2, 3].map(presses),
            [Some(false), Some(true), None, Some(false)]
        );
        assert!(tracker.together().is_pressed(ScreenButton::Confirm));
    }
}
