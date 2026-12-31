use crate::account::PlayerName;
use crate::friend::Occupation;
use crate::party::{MemberNote, PartyPass};
use crate::service::{Contest, PlayerRequest, PrizeRequest};

/// What a player asks of the others.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlayerOrder {
    /// Ask somebody to be a friend, or agree to it.
    Befriend(PlayerName),
    /// Stop being friends, or refuse it.
    Unfriend(PlayerName),
    /// Ask a friend to come into the party.
    Invite(PlayerName),
    /// Do not go into the party of a friend who has asked for it.
    Decline(PlayerName),
    /// Go into the party of a friend.
    Join(PlayerName),
    /// Go into the party that a pass is for.
    UsePass(PartyPass),
    /// Show something to the others of the party, and to those of every party the player comes into.
    ShowNote(MemberNote),
    /// Let everybody come into the party or not, which only the first one of it asks and only the server follows.
    ShowParty(bool),
    /// Ask the server which parties everybody may come into.
    AskParties,
    /// Send somebody away from the party, which only the first one of it asks.
    Expel(PlayerName),
    /// Leave the party.
    LeaveParty,
    /// Tell what the player does.
    Occupy(Occupation),
    /// Start to play with everybody who is in the party, which only the first one of it asks.
    Start,
    /// Come into the game that the party plays, as soon as there is a place, or do not any more.
    Enter(bool),
    /// Go and play the battle that the server has given.
    Meet(Box<Contest>),
    /// Ask something to the server, or tell it something.
    Request(PlayerRequest),
    /// Ask the server for the files of a prize.
    Fetch(PrizeRequest),
}
