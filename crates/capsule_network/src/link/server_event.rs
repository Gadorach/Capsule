use iroh::endpoint::{Connection, RecvStream, SendStream};

use super::ServerFault;
use crate::service::{PrizeFiles, PrizeRequest, ServerMessage, ServerWelcome};

/// Something that comes from the server.
#[derive(Debug)]
pub enum ServerEvent {
    /// It has answered to a call, or not.
    Called(Result<ServerOpening, ServerFault>),
    /// It says something.
    Said {
        /// The number of the connection.
        line: usize,
        /// What it says.
        message: ServerMessage,
    },
    /// Nothing comes from it any more.
    Gone {
        /// The number of the connection.
        line: usize,
    },
    /// The files of a prize have come, or not.
    Fetched {
        /// What was asked.
        request: PrizeRequest,
        /// The files.
        files: Option<PrizeFiles>,
    },
}

/// A connection with the server, which has let the player in.
#[derive(Debug)]
pub struct ServerOpening {
    /// What it has said first.
    pub welcome: Box<ServerWelcome>,
    /// The connection.
    pub connection: Connection,
    /// The way to it.
    pub sending: SendStream,
    /// The way from it.
    pub receiving: RecvStream,
}
