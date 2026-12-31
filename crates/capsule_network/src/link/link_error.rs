use std::io;

use iroh::endpoint::{BindError, InvalidSocketAddr};

use super::ServerFault;
use crate::directory::DirectoryError;
use crate::friend::BookFileError;

/// A computer cannot be online.
#[derive(Debug, thiserror::Error)]
pub enum LinkError {
    /// The system refuses the thread of the link, or what it waits with.
    #[error("the link cannot have its own thread")]
    Thread(#[source] io::Error),
    /// The system gives nothing to talk with.
    #[error("the network cannot be used")]
    Endpoint(#[source] Box<BindError>),
    /// The system refuses the address of this very computer.
    #[error("the address of this computer cannot be used")]
    Address(#[source] InvalidSocketAddr),
    /// Nobody answers.
    #[error("no relay answers")]
    Silence,
    /// Nobody tells who has a name.
    #[error("the names of the players are not known")]
    Directory(#[from] DirectoryError),
    /// The server does not let the player in.
    #[error("the server cannot be used")]
    Server(#[from] ServerFault),
    /// The friends of the player are not known.
    #[error("the friends of the player are not known")]
    Friends(#[from] BookFileError),
}
