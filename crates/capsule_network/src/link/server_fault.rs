use iroh::endpoint::{ConnectWithOptsError, ConnectingError, ConnectionError, WriteError};

use super::FrameError;
use crate::message::{MessageError, SignInRefusal};

/// The server does not let the player in.
#[derive(Debug, thiserror::Error)]
pub enum ServerFault {
    /// The account cannot be used.
    #[error("the server does not take the account: {0:?}")]
    Refused(SignInRefusal),
    /// Nothing leads to it.
    #[error("nothing leads to the server")]
    Unreached(#[from] Box<ConnectWithOptsError>),
    /// It does not take the connection.
    #[error("the server does not take the connection")]
    Closed(#[from] Box<ConnectingError>),
    /// The connection is over at once.
    #[error("the connection with the server is over")]
    Lost(#[from] ConnectionError),
    /// It does not hear the player.
    #[error("the server does not hear the player")]
    Deaf(#[from] WriteError),
    /// It says nothing.
    #[error("the server does not say who comes in")]
    Mute(#[from] FrameError),
    /// It says something else than what a server does.
    #[error("the server says something that means nothing")]
    Nonsense(#[from] MessageError),
    /// It does not welcome the player first.
    #[error("the server says something else than what comes first")]
    OutOfPlace,
    /// Its key is not one.
    #[error("the key of the server is not one")]
    Unknown,
    /// It takes too long.
    #[error("the server does not answer")]
    Silence,
}
