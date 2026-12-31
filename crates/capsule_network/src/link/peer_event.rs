use iroh::endpoint::{Connection, RecvStream, SendStream};

use super::farewell::Farewell;
use super::server_event::ServerEvent;
use crate::account::PublicKey;
use crate::directory::{DirectoryError, NameRecord};
use crate::hub::{Lookup, LookupAnswer};
use crate::message::{PeerMessage, PeerUpdate};

/// Something that comes from the network.
#[derive(Debug)]
pub enum PeerEvent {
    /// Another computer is there.
    Opened(Opening),
    /// A computer that was looked for is not there.
    Unreached(PublicKey),
    /// A computer says something.
    Heard {
        /// Its player.
        peer: PublicKey,
        /// The number of the connection.
        line: usize,
        /// What it says.
        said: Heard,
    },
    /// The directory of the names has answered.
    Answered {
        /// What was asked.
        lookup: Lookup,
        /// The answer.
        answer: LookupAnswer,
    },
    /// The directory tells who has the name of the player.
    Watched(Result<Option<NameRecord>, DirectoryError>),
    /// Something comes from the server.
    Server(ServerEvent),
}

/// What comes from another computer.
#[derive(Debug)]
pub enum Heard {
    /// Something that always comes.
    Message(PeerMessage),
    /// Something that is repeated.
    Update(PeerUpdate),
    /// Something that means nothing.
    Nonsense,
    /// Nothing any more, and what it has told about it.
    End(Option<Farewell>),
}

/// A connection with another computer, and its ways for what always comes.
#[derive(Debug)]
pub struct Opening {
    /// The player of the other computer.
    pub peer: PublicKey,
    /// Whether this computer has looked for the other one.
    pub is_own: bool,
    /// The connection.
    pub connection: Connection,
    /// The way to the other computer.
    pub sending: SendStream,
    /// The way from it.
    pub receiving: RecvStream,
}
