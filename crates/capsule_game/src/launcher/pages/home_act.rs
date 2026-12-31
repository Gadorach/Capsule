use super::HomeButton;

/// What the player does on the first page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HomeAct {
    /// Uses a button.
    Use(HomeButton),
    /// Makes the game louder by some steps, or quieter.
    TurnVolume(i8),
}
