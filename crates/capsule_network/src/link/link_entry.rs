use std::path::PathBuf;

use super::AccountChoice;
use crate::fingerprint::Fingerprint;
use crate::friend::Occupation;
use crate::meeting::MeetingPlace;
use crate::party::MemberNote;
use crate::service::ServerAddress;

/// How a player comes online.
#[derive(Debug, Clone)]
pub struct LinkEntry {
    /// Where the computers of the players find each other.
    pub meeting: MeetingPlace,
    /// The server that keeps the names, or nothing when the directory of the meeting place does.
    pub server: Option<ServerAddress>,
    /// The account.
    pub account: AccountChoice,
    /// The folder that has the friends of each account, or nothing to forget them.
    pub friends: Option<PathBuf>,
    /// What the game of the computer is made of.
    pub fingerprint: Fingerprint,
    /// What the player does.
    pub occupation: Occupation,
    /// What the player shows the others of their party.
    pub note: MemberNote,
}
