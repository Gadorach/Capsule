/// What a mod is for the game, in the order in which they are loaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ModificationRole {
    /// It lets several computers play together, which the game always does.
    Multiplayer,
    /// It is a mode that is always on in the games that several computers play, and that the player turns on or off for the others.
    SharedMode,
    /// It is one of those that the player turns on or off, whoever made it.
    Added,
}
