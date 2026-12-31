use std::time::Duration;

use capsule_network::link::write_frame;
use capsule_network::message::written;
use capsule_network::service::ServerMessage;
use iroh::endpoint::{Connection, SendStream};
use tokio::sync::mpsc::{Receiver, Sender, channel};
use tokio::time::timeout;
use tracing::{debug, warn};

/// Most messages that wait for a player who does not listen.
const WAITING_LETTERS: usize = 64;
/// Longest time the last message takes to come.
const FAREWELL_TIME: Duration = Duration::from_secs(5);

/// What ties the server to a player.
///
/// Once it is dropped, the connection ends as soon as the player has everything that has been said.
#[derive(Debug)]
pub struct PlayerLine {
    connection: Connection,
    letters: Sender<Vec<u8>>,
}

impl PlayerLine {
    /// Talks to a player.
    pub fn open(connection: Connection, sending: SendStream) -> Self {
        let (letters, posted) = channel(WAITING_LETTERS);
        tokio::spawn(write_all(connection.clone(), sending, posted));
        Self { connection, letters }
    }

    /// The number of its connection.
    pub fn number(&self) -> usize {
        self.connection.stable_id()
    }

    /// Says something, and tells whether the player still listens.
    pub fn say(&self, message: &ServerMessage) -> bool {
        match written(message) {
            Ok(bytes) => self.letters.try_send(bytes).is_ok(),
            Err(error) => {
                warn!("a player is not told something: {error}");
                true
            }
        }
    }
}

/// Writes each message, then ends the connection.
async fn write_all(connection: Connection, mut sending: SendStream, mut posted: Receiver<Vec<u8>>) {
    while let Some(bytes) = posted.recv().await {
        if let Err(error) = write_frame(&mut sending, &bytes).await {
            debug!(%error, "a player does not listen any more");
            break;
        }
    }
    if sending.finish().is_ok() {
        // The player may have gone meanwhile.
        let _ = timeout(FAREWELL_TIME, sending.stopped()).await;
    }
    connection.close(0_u32.into(), &[]);
}
