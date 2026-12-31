use capsule_network::account::PublicKey;

use super::MatchPlace;

/// What the server does for a tournament.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TournamentOrder {
    /// Two players have to meet.
    Meet {
        /// Their match.
        place: MatchPlace,
        /// The two players.
        players: [PublicKey; 2],
        /// How many players are left in this round.
        left: usize,
    },
    /// Somebody has won.
    Crown(PublicKey),
}
