use serde::{Deserialize, Serialize};

use super::{MemberNote, PartyPass};
use crate::account::PlayerName;
use crate::fingerprint::Difference;

/// A party that everybody may come into, as somebody who is not there sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublicParty {
    /// What lets the player in, as long as everybody may come.
    pub pass: PartyPass,
    /// The name of its first player.
    pub first: PlayerName,
    /// How many players there are.
    pub players: usize,
    /// How many there can be.
    pub most: usize,
    /// Whether a game goes on that those who come can play.
    pub is_open: bool,
    /// What its first player shows.
    pub note: MemberNote,
    /// What prevents the player from coming, when their game is not the same.
    pub difference: Option<Difference>,
}

impl PublicParty {
    /// Most parties that somebody is told of at once.
    pub const MOST: usize = 50;
}
