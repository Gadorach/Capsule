use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use iroh::endpoint::{Connection, ConnectionError, RecvStream, SendStream};
use tokio::sync::mpsc::{Sender, UnboundedReceiver, UnboundedSender, unbounded_channel};
use tracing::debug;

use super::farewell::Farewell;
use super::frame::{FrameError, read_frame, write_frame};
use super::peer_event::{Heard, Opening, PeerEvent};
use crate::account::PublicKey;
use crate::message::{PeerMessage, PeerUpdate, WireMessage, read, written};

/// Most bytes that wait for a computer that does not listen, which is more than anybody has to be told at once.
const MOST_WAITING: usize = 64 * 1024 * 1024;

/// What ties this computer to another one.
#[derive(Debug)]
pub struct PeerLine {
    /// The connection this computer talks on.
    connection: Connection,
    letters: UnboundedSender<Vec<u8>>,
    /// The number of bytes that have been said and not sent yet.
    waiting: Arc<AtomicUsize>,
    /// The connection the other computer talks on when it is another one, and the way to it that nothing uses.
    theirs: Option<(Connection, SendStream)>,
    /// Whether this computer has looked for the other one.
    is_own: bool,
    /// Whether the other computer has already talked on the connection that this one has opened.
    has_heard: bool,
    /// Since when it is there.
    pub opened_at: Duration,
}

impl PeerLine {
    /// Listens to another computer, what it says becoming events.
    pub fn open(opening: Opening, opened_at: Duration, events: Sender<PeerEvent>) -> Self {
        let Opening {
            peer,
            is_own,
            connection,
            sending,
            receiving,
        } = opening;
        let (letters, posted) = unbounded_channel();
        let ear = Ear {
            peer,
            line: connection.stable_id(),
            events,
        };
        let waiting = Arc::new(AtomicUsize::new(0));
        tokio::spawn(write_all(sending, posted, Arc::clone(&waiting)));
        ear.listen(&connection, receiving);
        Self {
            connection,
            letters,
            waiting,
            theirs: None,
            is_own,
            has_heard: false,
            opened_at,
        }
    }

    /// Whether the other computer may talk on another connection, both having looked for each other at the same time.
    ///
    /// None of them closes any connection then, since something may already be on its way there.
    pub const fn is_unheard(&self) -> bool {
        self.is_own && !self.has_heard && self.theirs.is_none()
    }

    /// Listens to the other computer on the connection it has opened too.
    pub fn hear_on(&mut self, opening: Opening, events: Sender<PeerEvent>) {
        let ear = Ear {
            peer: opening.peer,
            line: opening.connection.stable_id(),
            events,
        };
        ear.listen(&opening.connection, opening.receiving);
        self.theirs = Some((opening.connection, opening.sending));
    }

    /// Takes something that has come, and tells whether it is from one of its connections.
    pub fn take(&mut self, number: usize) -> bool {
        let is_first = self.connection.stable_id() == number;
        self.has_heard |= is_first;
        is_first || self.theirs().is_some_and(|theirs| theirs.stable_id() == number)
    }

    fn theirs(&self) -> Option<&Connection> {
        self.theirs.as_ref().map(|(connection, _)| connection)
    }

    /// Says something that always comes, and tells whether the other computer still listens.
    pub fn say(&self, message: &PeerMessage) -> bool {
        match written(message) {
            Ok(bytes) => {
                let waiting = self.waiting.fetch_add(bytes.len(), Ordering::Relaxed);
                // An event tells when the connection is over.
                drop(self.letters.send(bytes));
                waiting <= MOST_WAITING
            }
            Err(error) => {
                debug!(%error, "a message is not sent");
                true
            }
        }
    }

    /// Says something that is said again until it has come.
    pub fn repeat(&self, update: &PeerUpdate) {
        let sent = written(update).map(|bytes| self.connection.send_datagram(bytes.into()));
        match sent {
            Ok(Ok(())) => {}
            Ok(Err(error)) => debug!(%error, "an update is not sent"),
            Err(error) => debug!(%error, "an update cannot be written"),
        }
    }

    /// How long a message takes to go to the other computer and back.
    pub fn round_trip(&self) -> Option<Duration> {
        let paths = self.connection.paths();
        let used = paths.iter().find(|path| path.is_selected());
        used.map(|path| path.rtt())
    }

    /// Ends the connection, what has been said before being lost if it has not come yet.
    pub fn close(&self, farewell: Farewell) {
        for connection in self.theirs().into_iter().chain([&self.connection]) {
            connection.close(farewell.code(), &[]);
        }
    }
}

/// Where what a computer says goes.
#[derive(Debug, Clone)]
struct Ear {
    peer: PublicKey,
    line: usize,
    events: Sender<PeerEvent>,
}

impl Ear {
    /// Tells everything that comes on a connection.
    fn listen(self, connection: &Connection, receiving: RecvStream) {
        tokio::spawn(read_all(receiving, self.clone()));
        tokio::spawn(hear_updates(connection.clone(), self));
    }

    /// Tells what has come, and whether anybody listens.
    async fn hear(&self, said: Heard) -> bool {
        let event = PeerEvent::Heard {
            peer: self.peer,
            line: self.line,
            said,
        };
        self.events.send(event).await.is_ok()
    }
}

/// Writes each message after its length.
async fn write_all(
    mut sending: SendStream,
    mut posted: UnboundedReceiver<Vec<u8>>,
    waiting: Arc<AtomicUsize>,
) {
    while let Some(bytes) = posted.recv().await {
        if let Err(error) = write_frame(&mut sending, &bytes).await {
            debug!(%error, "nothing is written any more");
            return;
        }
        waiting.fetch_sub(bytes.len(), Ordering::Relaxed);
    }
}

/// Reads the messages until one of them cannot be.
async fn read_all(mut receiving: RecvStream, ear: Ear) {
    loop {
        let bytes = match read_frame(&mut receiving, PeerMessage::LONGEST).await {
            Ok(bytes) => bytes,
            // The end of the connection is told elsewhere.
            Err(FrameError::Over(_)) => return,
            Err(FrameError::TooLong { .. }) => {
                ear.hear(Heard::Nonsense).await;
                return;
            }
        };
        let said = read(&bytes).map_or(Heard::Nonsense, Heard::Message);
        let is_over = matches!(said, Heard::Nonsense);
        if !ear.hear(said).await || is_over {
            return;
        }
    }
}

/// Reads what is repeated until the connection is over.
async fn hear_updates(connection: Connection, ear: Ear) {
    let error: ConnectionError = loop {
        match connection.read_datagram().await {
            Ok(bytes) => {
                let said = read(&bytes).map_or(Heard::Nonsense, Heard::Update);
                if !ear.hear(said).await {
                    return;
                }
            }
            Err(error) => break error,
        }
    };
    ear.hear(Heard::End(Farewell::told(&error))).await;
}
