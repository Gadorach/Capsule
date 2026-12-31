use serde::{Deserialize, Serialize};

/// How the computer shows the game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShownGame {
    /// Whether the window covers the display.
    pub full_screen: bool,
    /// Whether the picture covers the window whatever its shape, instead of keeping the one of the original.
    pub fills_window: bool,
    /// Whether every picture waits for the display.
    pub vertical_sync: bool,
    /// Pixels drawn along a line of the game, as a percentage of those of the window.
    pub resolution: u32,
    /// Samples per pixel, which smooth the edges.
    pub samples: u32,
    /// Whether the number of pictures in a second is written over the game.
    pub counts_pictures: bool,
}
