/// What becomes of the disc.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiscState {
    /// The player has not chosen any that can be used.
    Unknown,
    /// It is being read.
    Loading,
    /// The game can be played with it.
    Ready {
        /// Its identifier.
        game_id: String,
    },
}

impl DiscState {
    /// Whether the player can ask for the game.
    pub fn is_playable(&self) -> bool {
        *self != Self::Unknown
    }
}
