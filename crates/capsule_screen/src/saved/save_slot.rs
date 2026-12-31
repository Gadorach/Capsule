/// Which of the saves the game keeps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SaveSlot {
    /// The one of the player, which every screen uses.
    Player,
    /// The one of somebody who comes to trade or to play with the player.
    Guest,
    /// One of those of the others who have come to play, from the first one after that guest.
    Other(usize),
}

impl SaveSlot {
    /// Those that are always there, in their order on the screen.
    pub const USUAL: [Self; 2] = [Self::Player, Self::Guest];
}
