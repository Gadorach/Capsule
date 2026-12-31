use super::LinkEnd;
use crate::account::PlayerName;
use crate::friend::FriendState;
use crate::game::GameLink;
use crate::message::Refusal;
use crate::party::{PartyState, PublicParty};
use crate::service::{PrizeFiles, PrizeRequest, ServerMessage};

/// What a player who is online learns of the others.
#[derive(Debug)]
pub enum LinkNews {
    /// The computer uses the account that has this name.
    SignedIn(PlayerName),
    /// Everybody in the list of the player.
    Friends(Vec<FriendState>),
    /// The party of the player.
    Party(PartyState),
    /// The parties that everybody may come into, or nothing once the server that keeps them is not there any more.
    Parties(Option<Vec<PublicParty>>),
    /// What the player has just asked cannot be done.
    Refused(Refusal),
    /// The party is about to play.
    Gathering(GameLink),
    /// The server that keeps the ranking and the tournaments is there, or not any more.
    Server(bool),
    /// What this server tells the player.
    Told(Box<ServerMessage>),
    /// The files of a prize, unless the player cannot have them.
    Prize {
        /// What was asked.
        request: PrizeRequest,
        /// The files.
        files: Option<PrizeFiles>,
    },
    /// Nothing comes any more.
    Ended(LinkEnd),
}
