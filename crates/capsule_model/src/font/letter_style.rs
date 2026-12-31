/// How the letters of a font are drawn, the lengths being in pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LetterStyle {
    /// Height of the capital letters.
    pub height: f32,
    /// How much wider than in the font the letters are.
    pub stretch: f32,
    /// What is added around the letters to make them bolder.
    pub weight: f32,
    /// What is added after each letter.
    pub spacing: f32,
    /// How far the letters lean to the right, in shares of their height.
    pub slant: f32,
    /// Width of the line around the letters.
    pub edge: f32,
    /// Colour of the letters: red, green and blue.
    pub colour: [u8; 3],
    /// Colour of the line around them.
    pub edge_colour: [u8; 3],
}
