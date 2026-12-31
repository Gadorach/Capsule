use capsule_network::account::PublicKey;
use capsule_network::fingerprint::Fingerprint;

/// A player who looks for somebody to play a ranked battle with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seeker {
    /// The player.
    pub player: PublicKey,
    /// What their game is made of, which has to be the one of the other player.
    pub fingerprint: Fingerprint,
}
