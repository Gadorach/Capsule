/// Who gives the text of a script.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScriptOwner {
    /// The game.
    Game,
    /// The mod that receives the changes.
    Receiver,
    /// Another mod, which has this name.
    Other(String),
}
