use std::process;

use discord_rich_presence::DiscordIpc;
use serde_json::{Value, json};
use tracing::{debug, info, warn};

use super::{PresenceCard, PresenceError};

/// Kinds of the messages.
const FRAME: u8 = 1;
const CLOSE: u8 = 2;
const PING: u8 = 3;

/// What tells the answers from what Discord says by itself, and what the latter is about.
const COMMAND_FIELD: &str = "/cmd";
const EVENT: &str = "DISPATCH";
const EVENT_FIELD: &str = "/evt";
/// Name of the answers that tell a failure, and where they tell it.
const FAILURE: &str = "ERROR";
const REASON_FIELD: &str = "/data/message";
/// Name of what is said when the player goes to somebody from Discord, and where the pass of that one is.
const JOIN: &str = "ACTIVITY_JOIN";
const PASS_FIELD: &str = "/data/secret";

/// The way to the program of Discord on the same computer.
#[derive(Debug)]
pub(super) struct PresenceLink<Client: DiscordIpc> {
    client: Client,
    is_connected: bool,
    /// The passes that Discord has given since they were taken last.
    passes: Vec<String>,
}

impl<Client: DiscordIpc> PresenceLink<Client> {
    /// A way that has not been taken yet.
    pub(super) const fn new(client: Client) -> Self {
        Self {
            client,
            is_connected: false,
            passes: Vec::new(),
        }
    }

    /// Whether Discord was there the last time.
    pub(super) const fn is_connected(&self) -> bool {
        self.is_connected
    }

    /// Gives a card to Discord, a refused one being no better the next time.
    pub(super) fn show(&mut self, card: &PresenceCard) {
        match self.ask(card) {
            Ok(()) => {}
            Err(error @ (PresenceError::Refused { .. } | PresenceError::Unwritten(_))) => {
                warn!(?card, "{error}");
            }
            Err(error) => self.lose(&error),
        }
    }

    /// Hears what Discord has said by itself since the last time.
    pub(super) fn listen(&mut self) {
        // Nothing else tells whether there is something to read, which would be waited for without an end.
        let heard = self.client.send(json!({}), PING);
        let heard = heard.map_err(PresenceError::from).and_then(|()| self.hear());
        if let Err(error) = heard {
            self.lose(&error);
        }
    }

    /// Takes the passes that Discord has given to the player.
    pub(super) fn take_passes(&mut self) -> Vec<String> {
        std::mem::take(&mut self.passes)
    }

    fn lose(&mut self, error: &PresenceError) {
        debug!(?error, "{error}");
        self.is_connected = false;
    }

    fn ask(&mut self, card: &PresenceCard) -> Result<(), PresenceError> {
        if !self.is_connected {
            self.client.connect()?;
            self.is_connected = true;
            info!("Discord is there");
            let subscribed = self.command(json!({ "cmd": "SUBSCRIBE", "evt": JOIN }));
            match subscribed {
                Err(error @ PresenceError::Refused { .. }) => warn!("nobody comes from Discord: {error}"),
                subscribed => subscribed?,
            }
        }
        let arguments = json!({ "pid": process::id(), "activity": card.activity()? });
        self.command(json!({ "cmd": "SET_ACTIVITY", "args": arguments }))
    }

    /// Asks something, which Discord does or refuses.
    fn command(&mut self, mut command: Value) -> Result<(), PresenceError> {
        // Each one is answered before the next one, so that they need not be told apart.
        command["nonce"] = command["cmd"].clone();
        self.client.send(command, FRAME)?;
        let answer = self.hear()?;
        if text(&answer, EVENT_FIELD) == Some(FAILURE) {
            let reason = text(&answer, REASON_FIELD).unwrap_or_default().to_owned();
            return Err(PresenceError::Refused { reason });
        }
        Ok(())
    }

    /// Hears everything until the answer to what has been said last, and gives that answer.
    fn hear(&mut self) -> Result<Value, PresenceError> {
        loop {
            let (kind, said) = self.client.recv()?;
            if kind == u32::from(CLOSE) {
                return Err(PresenceError::Closed);
            }
            if text(&said, COMMAND_FIELD) != Some(EVENT) {
                return Ok(said);
            }
            if text(&said, EVENT_FIELD) == Some(JOIN)
                && let Some(pass) = text(&said, PASS_FIELD)
            {
                self.passes.push(pass.to_owned());
            }
        }
    }
}

/// A text somewhere in what Discord says.
fn text<'a>(said: &'a Value, path: &str) -> Option<&'a str> {
    said.pointer(path).and_then(Value::as_str)
}

impl<Client: DiscordIpc> Drop for PresenceLink<Client> {
    /// Discord forgets the card with the connection.
    fn drop(&mut self) {
        if self.is_connected {
            // Discord may have been closed before.
            let _ = self.client.close();
        }
    }
}
