use serde::{Deserialize, Serialize};

use super::PrizeDigest;
use crate::account::PublicKey;
use crate::message::WireMessage;

/// What a player asks on a connection of its own to get the files of a prize.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrizeRequest {
    /// The prize.
    pub digest: PrizeDigest,
    /// Whoever has won it, who is the player or somebody who plays with them, or nobody for what the server gives to everybody.
    pub owner: Option<PublicKey>,
}

impl WireMessage for PrizeRequest {
    const LONGEST: usize = 128;
}
