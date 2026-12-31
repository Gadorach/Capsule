use capsule_model::font::LetterStyle;
use serde::{Deserialize, Serialize};

use crate::asset::AssetName;

/// How a name is written when the game has no picture of it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LetteringDefinition {
    /// The fonts, the first one there that has the letters of a name writing it.
    pub fonts: Vec<LetteringFont>,
    /// Height of the capital letters, in units of the screen.
    pub height: f32,
    /// Width of the line around the letters, in the same units.
    #[serde(default)]
    pub edge: f32,
    /// How far the letters lean to the right, in shares of their height.
    #[serde(default)]
    pub slant: f32,
    /// Colour of the letters: red, green and blue.
    pub colour: [u8; 3],
    /// Colour of the line around them.
    #[serde(default)]
    pub edge_colour: [u8; 3],
    /// Whether the middle of the name is at its place, instead of its left side.
    #[serde(default)]
    pub is_centred: bool,
    /// Pixels of the picture in a unit.
    #[serde(default = "whole")]
    pub density: f32,
}

/// A font, and what brings its letters near those of the game.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LetteringFont {
    /// Where it is.
    #[serde(flatten)]
    pub source: FontSource,
    /// How much wider the letters are than in the font.
    #[serde(default = "whole")]
    pub stretch: f32,
    /// What is added around the letters to make them bolder, in units of the screen.
    #[serde(default)]
    pub weight: f32,
    /// What is added after each letter, in the same units.
    #[serde(default)]
    pub spacing: f32,
}

/// Where a font is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FontSource {
    /// Among those of the computer, under this name.
    Installed(String),
    /// In a file of the game or of a mod.
    File(AssetName),
}

const fn whole() -> f32 {
    1.0
}

impl LetteringDefinition {
    /// How the letters of one of its fonts are drawn.
    #[must_use]
    pub fn style(&self, font: &LetteringFont) -> LetterStyle {
        LetterStyle {
            height: self.height * self.density,
            stretch: font.stretch,
            weight: font.weight * self.density,
            spacing: font.spacing * self.density,
            slant: self.slant,
            edge: self.edge * self.density,
            colour: self.colour,
            edge_colour: self.edge_colour,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_denser_picture_has_larger_letters_in_pixels() {
        let written = r#"
            fonts = [{ installed = "Any" }, { file = "any.ttf", stretch = 1.5, weight = 0.5 }]
            height = 20.0
            density = 2.0
            colour = [255, 255, 255]
        "#;
        let definition: LetteringDefinition = toml::from_str(written).expect("a valid definition");
        assert_eq!(
            definition.fonts[0].source,
            FontSource::Installed("Any".to_owned())
        );
        let style = definition.style(&definition.fonts[1]);
        assert_eq!((style.height, style.stretch, style.weight), (40.0, 1.5, 1.0));
        assert_eq!(style.edge_colour, [0; 3]);
    }
}
