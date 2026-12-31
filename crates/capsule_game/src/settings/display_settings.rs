use capsule_content::definition::PictureDefinition;
use capsule_screen::computer::ShownGame;
use serde::{Deserialize, Serialize};

use crate::drawing::FULL_RESOLUTION;

/// Samples per pixel the player gets before any choice.
const USUAL_SAMPLES: u32 = 4;
/// Width and height of the first window, which has the shape of the original.
const USUAL_SIZE: [u32; 2] = [960, 720];

/// How the game is shown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DisplaySettings {
    /// Width and height of the window, in the units of the system.
    pub size: [u32; 2],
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

impl DisplaySettings {
    /// Percentages of the resolution the player can choose.
    pub const RESOLUTIONS: [u32; 6] = [25, 50, 75, FULL_RESOLUTION, 150, 200];

    /// Percentage of the resolution that is drawn, the one of a file written by hand staying usable.
    #[must_use]
    pub fn drawn_resolution(&self) -> u32 {
        let [lowest, .., highest] = Self::RESOLUTIONS;
        self.resolution.clamp(lowest, highest)
    }

    /// Width and height of the shape that the picture can take in a window.
    #[must_use]
    pub const fn shape_in(&self, window: [u32; 2]) -> [u32; 2] {
        if self.fills_window {
            window
        } else {
            PictureDefinition::ORIGINAL_SHAPE
        }
    }

    /// How the game is shown, as the screens know it.
    #[must_use]
    pub const fn shown(&self) -> ShownGame {
        ShownGame {
            full_screen: self.full_screen,
            fills_window: self.fills_window,
            vertical_sync: self.vertical_sync,
            resolution: self.resolution,
            samples: self.samples,
            counts_pictures: self.counts_pictures,
        }
    }

    /// Shows the game as a screen asks, `samples` being the numbers the graphics card has.
    ///
    /// What cannot be chosen stays as it is.
    pub fn show(&mut self, asked: ShownGame, samples: &[u32]) {
        self.full_screen = asked.full_screen;
        self.fills_window = asked.fills_window;
        self.vertical_sync = asked.vertical_sync;
        self.counts_pictures = asked.counts_pictures;
        if Self::RESOLUTIONS.contains(&asked.resolution) {
            self.resolution = asked.resolution;
        }
        if samples.contains(&asked.samples) {
            self.samples = asked.samples;
        }
    }
}

impl Default for DisplaySettings {
    fn default() -> Self {
        Self {
            size: USUAL_SIZE,
            full_screen: false,
            fills_window: true,
            vertical_sync: true,
            resolution: FULL_RESOLUTION,
            samples: USUAL_SAMPLES,
            counts_pictures: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_old_or_partial_file_keeps_the_usual_choices() {
        let settings: DisplaySettings = toml::from_str("full_screen = true").expect("valid settings");
        let expected = DisplaySettings {
            full_screen: true,
            ..DisplaySettings::default()
        };
        assert_eq!(settings, expected);
    }

    #[test]
    fn an_impossible_resolution_is_brought_back() {
        let settings = DisplaySettings {
            resolution: 0,
            ..DisplaySettings::default()
        };
        assert_eq!(settings.drawn_resolution(), DisplaySettings::RESOLUTIONS[0]);
    }

    #[test]
    fn the_picture_keeps_the_shape_of_the_original_when_it_does_not_fill_the_window() {
        let window = [1920, 1080];
        let mut settings = DisplaySettings::default();
        assert_eq!(settings.shape_in(window), window);
        settings.fills_window = false;
        assert_eq!(settings.shape_in(window), PictureDefinition::ORIGINAL_SHAPE);
    }

    #[test]
    fn a_screen_only_chooses_among_what_there_is() {
        let mut settings = DisplaySettings::default();
        let asked = ShownGame {
            full_screen: true,
            fills_window: false,
            resolution: 150,
            samples: 8,
            ..settings.shown()
        };
        settings.show(asked, &[1, 4]);
        assert_eq!(
            settings.shown(),
            ShownGame {
                samples: USUAL_SAMPLES,
                ..asked
            }
        );
        settings.show(
            ShownGame {
                resolution: 7,
                ..asked
            },
            &[8],
        );
        assert_eq!(settings.shown(), asked);
    }
}
