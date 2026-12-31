use super::{AskedKey, ShownGame};

/// What a screen asks of the computer of the player.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ComputerOrder {
    /// Show the game in another way.
    Show(ShownGame),
    /// Put the next key that the player presses in a place.
    AwaitKey(AskedKey),
    /// Do not wait for any key any more.
    KeepKeys,
    /// Take a key away.
    RemoveKey(AskedKey),
    /// Give a device its usual keys back.
    ResetKeys(String),
}
