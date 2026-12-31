use serde::Serialize;

use super::{AskedKey, DeviceSheet, ShownGame};

/// What a screen knows of the computer of the player.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ComputerSheet {
    /// How the game is shown.
    pub shown: ShownGame,
    /// Percentages of the resolution the player can choose.
    pub resolutions: Vec<u32>,
    /// Numbers of samples per pixel the graphics card has.
    pub samples: Vec<u32>,
    /// What the player can play with.
    pub devices: Vec<DeviceSheet>,
    /// The place that the next key goes to, if a screen waits for one.
    pub awaited: Option<AskedKey>,
}
