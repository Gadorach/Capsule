use capsule_network::account::{PlayerName, PublicKey};

/// What a tournament needs to know of the players.
pub trait KnownPlayers {
    /// Whether a player is online.
    fn is_there(&self, player: &PublicKey) -> bool;
    /// Whether a player who is online plays nothing that counts.
    fn is_free(&self, player: &PublicKey) -> bool;
    /// What a player has in the ranking.
    fn points(&self, player: &PublicKey) -> i32;
    /// The name of a player, unless the server has forgotten them.
    fn name(&self, player: &PublicKey) -> Option<PlayerName>;
}
