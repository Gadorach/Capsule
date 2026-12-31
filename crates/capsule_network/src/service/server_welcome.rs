use serde::{Deserialize, Serialize};

use super::{Prize, Standing, TournamentState};
use crate::account::PlayerName;
use crate::friend::FriendBook;

/// What the server tells a player who comes in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerWelcome {
    /// The name of the account, as it was first written.
    pub name: PlayerName,
    /// The friends of the player, on whichever computer they were made.
    pub friends: FriendBook,
    /// What the player has done in the contests.
    pub standing: Standing,
    /// What the player has won.
    pub prizes: Vec<Prize>,
    /// What the server gives to everybody, by name.
    pub gifts: Vec<Prize>,
    /// The tournaments that are there.
    pub tournaments: Vec<TournamentState>,
}
