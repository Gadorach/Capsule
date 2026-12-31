use serde::{Deserialize, Serialize};

use super::ScreenGoal;
use crate::definition::common::left_out::is_unset;

/// Something the player can choose on a screen.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddedChoice {
    /// The piece of the contents that shows it.
    pub piece: String,
    /// Its rank among the choices, the lowest one being chosen first.
    #[serde(default, skip_serializing_if = "is_unset")]
    pub order: f32,
    /// What it does.
    pub goal: ScreenGoal,
    /// The piece that turns around it until the player is on it, if any, as the words around the gears of the main menu.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ring: Option<String>,
    /// The piece that is only there while the player is on it, if any, as the flat words of the main menu.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// How far this label is from it towards the camera, or nothing for the place that the label has by itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label_near: Option<f32>,
    /// How much it turns around its own axis at each tick, in degrees.
    #[serde(default, skip_serializing_if = "is_unset")]
    pub turn: f32,
    /// How much its ring does.
    #[serde(default, skip_serializing_if = "is_unset")]
    pub ring_turn: f32,
}

impl AddedChoice {
    /// A choice that a piece shows alone.
    #[must_use]
    pub const fn new(piece: String, goal: ScreenGoal) -> Self {
        Self {
            piece,
            order: 0.0,
            goal,
            ring: None,
            label: None,
            label_near: None,
            turn: 0.0,
            ring_turn: 0.0,
        }
    }

    /// The names of the pieces that come and go with it.
    pub fn followers_mut(&mut self) -> impl Iterator<Item = &mut Option<String>> {
        [&mut self.ring, &mut self.label].into_iter()
    }
}
