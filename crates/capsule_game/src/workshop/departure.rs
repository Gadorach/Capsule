/// Where the player goes from the editors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Departure {
    /// Back to the game.
    Game,
    /// Out of the program.
    Desktop,
    /// To a screen that the game knows once it has read its content again.
    Screen,
}
