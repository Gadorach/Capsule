use thiserror::Error;

/// The text is not something the player can do.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum InvalidGesture {
    /// What is done does not exist.
    #[error("`{0}` is not one of: click, double, move, drag, wheel, key, text, keypad, wait")]
    Action(String),
    /// A key or a button does not exist.
    #[error("`{0}` is not a key or a button")]
    Key(String),
    /// A place or a number is missing or wrong.
    #[error("`{0}` is not what it needs")]
    Field(String),
}
