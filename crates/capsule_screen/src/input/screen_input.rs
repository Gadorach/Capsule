use glam::Vec2;
use serde::{Deserialize, Serialize};

use super::ScreenButtons;

/// What the player does with a screen at one moment.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScreenInput {
    /// The buttons that are down, the stick counting as directions.
    pub buttons: ScreenButtons,
    /// Tilt of the stick, X to the right and Y upwards, of length 1 at most.
    pub stick: Vec2,
}

impl ScreenInput {
    /// What two controllers ask for together, the most tilted stick winning.
    #[must_use]
    pub fn or(self, other: Self) -> Self {
        let is_tilted_more = other.stick.length_squared() > self.stick.length_squared();
        Self {
            buttons: self.buttons.or(other.buttons),
            stick: if is_tilted_more { other.stick } else { self.stick },
        }
    }
}

impl From<ScreenButtons> for ScreenInput {
    fn from(buttons: ScreenButtons) -> Self {
        Self {
            buttons,
            stick: Vec2::ZERO,
        }
    }
}
