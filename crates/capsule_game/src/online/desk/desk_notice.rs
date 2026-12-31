use capsule_network::account::PlayerName;

/// What the player is told wherever they are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeskNotice {
    /// A friend wants the player in their party.
    Invited(PlayerName),
    /// Somebody wants to be a friend.
    Asked(PlayerName),
    /// The server has given the player a battle against somebody.
    Summoned(PlayerName),
    /// The server closes for a while in some minutes.
    Maintenance(u64),
    /// Somebody has come into the party.
    Joined(PlayerName),
    /// The player wants to go into a party, but nothing lets the content play with others.
    NoService,
}
