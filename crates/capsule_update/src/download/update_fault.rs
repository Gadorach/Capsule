use std::io;
use std::path::PathBuf;

use capsule_network::link::{FrameError, LinkError};
use capsule_network::message::MessageError;
use iroh::endpoint::{ConnectError, ConnectionError, ReadError, WriteError};

use crate::placing::PlacingError;
use crate::release::{PackingError, ReleaseError};

/// A release does not come.
#[derive(Debug, thiserror::Error)]
pub enum UpdateFault {
    /// This computer has nothing to talk with.
    #[error("the server cannot be called")]
    Link(#[from] LinkError),
    /// The key of the server is not one.
    #[error("the key of the server is not one")]
    Unknown,
    /// Nothing leads to it.
    #[error("nothing leads to the server")]
    Unreached(#[from] Box<ConnectError>),
    /// It does not answer in time.
    #[error("the server does not answer")]
    Silence,
    /// The connection is over.
    #[error("the connection with the server is over")]
    Lost(#[from] ConnectionError),
    /// It does not hear what is asked.
    #[error("the server does not hear what is asked")]
    Deaf(#[from] WriteError),
    /// What is asked cannot be said.
    #[error("what is asked from the server cannot be written")]
    Request(#[from] MessageError),
    /// It does not say which release is the last one.
    #[error("the server does not tell its last release")]
    Mute(#[from] FrameError),
    /// The bytes of a file do not come.
    #[error("a file does not come any more")]
    Cut(#[from] ReadError),
    /// It does not have a file any more.
    #[error("the server does not have all the files of its release")]
    Short,
    /// The list of the release is damaged.
    #[error("the list of the release is damaged")]
    Packing(#[from] PackingError),
    /// The list of the release is not text.
    #[error("the list of the release is not a text")]
    Letters(#[from] std::string::FromUtf8Error),
    /// The list of the release is not one.
    #[error("the release cannot be used")]
    Release(#[from] ReleaseError),
    /// A file is not the one that the release has.
    #[error("`{name}` is not the file of the release")]
    Damaged {
        /// Its path.
        name: String,
    },
    /// A file cannot be kept.
    #[error("cannot keep {}", path.display())]
    Unkept {
        /// The file.
        path: PathBuf,
        /// Why.
        #[source]
        source: io::Error,
    },
    /// The folder of the game cannot be used.
    #[error("the folder of the game cannot be used")]
    Folder(#[from] PlacingError),
}
