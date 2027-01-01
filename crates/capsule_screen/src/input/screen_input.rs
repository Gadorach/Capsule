use glam::Vec2;
use serde::{Deserialize, Serialize};

use super::{ScreenButton, ScreenButtons};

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
    /// The stick counts as directions on menus as well as movement in battle.
    #[must_use]
    pub fn with_stick(buttons: ScreenButtons, stick: Vec2) -> Self {
        use ScreenButton::{Down, Left, Right, Up};
        Self {
            buttons: buttons.or(tilted(stick, [Up, Down, Left, Right])),
            stick,
        }
    }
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

/// The eight directions of a stick, starting at 30 out of 72 units of tilt.
#[must_use]
pub fn tilted(stick: Vec2, [up, down, left, right]: [ScreenButton; 4]) -> ScreenButtons {
    let directions = [
        (stick.y, up),
        (-stick.y, down),
        (-stick.x, left),
        (stick.x, right),
    ];
    let length = stick.length();
    let least = 0.382_683_43 * length;
    directions
        .into_iter()
        .filter(|(tilt, _)| length >= 30.0 / 72.0 && *tilt > least)
        .map(|(_, button)| button)
        .collect()
}

impl From<ScreenButtons> for ScreenInput {
    fn from(buttons: ScreenButtons) -> Self {
        Self {
            buttons,
            stick: Vec2::ZERO,
        }
    }
}
