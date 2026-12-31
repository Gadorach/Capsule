use std::io;

use iroh_relay::server::SpawnError;

/// Nobody can meet on this computer.
#[derive(Debug, thiserror::Error)]
pub enum MeetingError {
    /// The system refuses a thread, or what it waits with.
    #[error("the meeting place cannot have its own thread")]
    Thread(#[source] io::Error),
    /// The relay cannot start.
    #[error("the relay cannot start")]
    Relay(#[source] Box<SpawnError>),
    /// The relay does not listen.
    #[error("the relay does not listen")]
    Unheard,
    /// The directory of the names cannot listen.
    #[error("the directory cannot listen")]
    Directory(#[source] io::Error),
}
