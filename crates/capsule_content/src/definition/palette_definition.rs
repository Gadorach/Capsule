use serde::{Deserialize, Serialize};

/// Colours of the letters.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PaletteDefinition {
    /// The colours, a text giving the position of its own.
    pub colours: Vec<LetterColour>,
}

/// Colour of a letter, as red, green and blue from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LetterColour {
    /// Colour of the letter itself.
    pub inside: [f32; 3],
    /// Colour around it.
    pub outline: [f32; 3],
}
