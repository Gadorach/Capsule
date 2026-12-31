/// A step of the drawing of a text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextToken {
    /// Draws a letter, given by its position in the file.
    Letter(usize),
    /// Leaves the width of a letter.
    Space,
    /// Leaves half the width of a letter.
    HalfSpace,
    /// Goes to the next line.
    Line,
    /// Changes the colour of what follows, or goes back to the one of the text.
    Colour(Option<usize>),
    /// Draws a text the game gives, by number.
    Variable(usize),
}
