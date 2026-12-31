use serde::{Deserialize, Serialize};

use crate::fingerprint::Fingerprint;

/// Why something that a player asks cannot be done.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Refusal {
    /// Nobody has this name.
    UnknownPlayer,
    /// Nothing tells who has this name.
    NoAnswer,
    /// The name is the one of the player.
    OwnName,
    /// The player or the other one has as many friends as a list can hold.
    FullList,
    /// The friend is not online any more, or cannot be reached.
    Offline,
    /// The party that the player has been given the word of is not there any more.
    GoneParty,
    /// Every place of the party is taken.
    FullParty,
    /// The first player of the party has sent the player away.
    Expelled,
    /// The computers of the party have another game.
    OtherGame(Box<Fingerprint>),
}
