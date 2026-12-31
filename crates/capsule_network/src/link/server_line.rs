use std::collections::BTreeMap;
use std::time::Duration;

use iroh::Endpoint;
use iroh::endpoint::{Connection, RecvStream, SendStream};
use tokio::sync::mpsc::{Sender, UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::time::timeout;
use tracing::{debug, info};

use super::frame::write_frame;
use super::peer_event::PeerEvent;
use super::server_call::{call, next};
use super::server_event::{ServerEvent, ServerOpening};
use super::{AccountChoice, LinkEnd, LinkError, LinkNews, ServerFault};
use crate::account::PublicKey;
use crate::friend::FriendBook;
use crate::hub::{Lookup, LookupAnswer, PlayerHub};
use crate::message::written;
use crate::service::{
    ContestNumber, ContestReport, PlayerRequest, PrizeDigest, PrizeFiles, PrizeRequest, ServerAddress,
    ServerMessage, ServerSignIn, ServerWelcome,
};

/// Time before the first try after the server has not answered.
const FIRST_REST: Duration = Duration::from_secs(2);
/// Longest time between two tries.
const LONGEST_REST: Duration = Duration::from_secs(30);
/// Time without the server after which the player is told that it is not there.
const PATIENCE: Duration = Duration::from_secs(30);
/// Longest time the files of a prize take to come.
const FETCH_TIME: Duration = Duration::from_secs(60);

/// What ties the player to the server, which is called again each time it is lost.
///
/// The player stays with the others meanwhile, since they talk to each other without it.
#[derive(Debug)]
pub struct ServerLine {
    endpoint: Endpoint,
    address: ServerAddress,
    sign_in: ServerSignIn,
    state: LineState,
    /// Calls that have failed since the server was there.
    failed: u32,
    /// Since when it is not there.
    lost_at: Option<Duration>,
    /// Whether the player has been told that it is there.
    is_told: bool,
    /// What the server has not answered yet.
    lookups: Vec<Lookup>,
    /// Those who play with the player.
    companions: Vec<PublicKey>,
    /// How contests have ended, as long as the server has not told that it knows it.
    reports: BTreeMap<ContestNumber, ContestReport>,
}

#[derive(Debug)]
enum LineState {
    /// The server is called at a moment.
    Resting(Duration),
    Calling,
    Open {
        connection: Connection,
        letters: UnboundedSender<Vec<u8>>,
    },
}

impl ServerLine {
    /// Calls the server, without which the computer can still use an account it knows.
    pub async fn enter(
        endpoint: &Endpoint,
        address: ServerAddress,
        account: &AccountChoice,
        friends: Option<FriendBook>,
        told: &Sender<PeerEvent>,
    ) -> Result<(Self, Option<Box<ServerWelcome>>), LinkEnd> {
        let sign_in = ServerSignIn {
            name: account.name.clone(),
            is_new: account.is_new,
            is_known: account.is_known,
            friends,
        };
        let opened = call(endpoint.clone(), address.clone(), sign_in.clone()).await;
        let mut line = Self {
            endpoint: endpoint.clone(),
            address,
            sign_in,
            state: LineState::Resting(FIRST_REST),
            failed: 0,
            lost_at: Some(Duration::ZERO),
            is_told: false,
            lookups: Vec::new(),
            companions: Vec::new(),
            reports: BTreeMap::new(),
        };
        match opened {
            Ok(opening) => {
                let welcome = line.open(opening, told);
                Ok((line, Some(welcome)))
            }
            Err(ServerFault::Refused(refusal)) => Err(LinkEnd::TurnedAway(refusal)),
            Err(fault) if account.is_known => {
                info!("the player comes without the server: {fault}");
                Ok((line, None))
            }
            Err(fault) => Err(LinkEnd::Unreachable(LinkError::Server(fault))),
        }
    }

    /// Talks to the server that has let the player in.
    fn open(&mut self, opening: ServerOpening, told: &Sender<PeerEvent>) -> Box<ServerWelcome> {
        let ServerOpening {
            welcome,
            connection,
            sending,
            receiving,
        } = opening;
        let (letters, posted) = unbounded_channel();
        tokio::spawn(write_all(sending, posted));
        tokio::spawn(read_all(connection.stable_id(), receiving, told.clone()));
        self.state = LineState::Open { connection, letters };
        // The account is there from now on.
        (self.sign_in.is_new, self.sign_in.is_known) = (false, true);
        (self.failed, self.lost_at) = (0, None);
        welcome
    }

    /// Calls the server when it is time to, and tells the player whether it is there.
    pub fn follow_time(&mut self, now: Duration, told: &Sender<PeerEvent>) -> Option<LinkNews> {
        if let LineState::Resting(until) = self.state
            && now >= until
        {
            self.state = LineState::Calling;
            let calling = call(self.endpoint.clone(), self.address.clone(), self.sign_in.clone());
            let told = told.clone();
            tokio::spawn(async move {
                let called = ServerEvent::Called(calling.await);
                // Nobody waits for it when the player has gone.
                let _ = told.send(PeerEvent::Server(called)).await;
            });
        }
        let is_there = match self.lost_at {
            None => true,
            Some(lost_at) => self.is_told && now.saturating_sub(lost_at) < PATIENCE,
        };
        (is_there != self.is_told).then(|| {
            self.is_told = is_there;
            LinkNews::Server(is_there)
        })
    }

    /// Asks the server something, or tells it something, which it learns later when it matters.
    pub fn request(&mut self, request: PlayerRequest) {
        match &request {
            PlayerRequest::Report { number, report } => {
                self.reports.insert(*number, *report);
            }
            PlayerRequest::Lend(companions) => {
                if self.companions == *companions {
                    return;
                }
                self.companions.clone_from(companions);
            }
            PlayerRequest::KeepFriends(friends) => self.sign_in.friends = Some(friends.clone()),
            _ => {}
        }
        self.say(&request);
    }

    /// Says something when the server is there.
    fn say(&self, request: &PlayerRequest) -> bool {
        let LineState::Open { letters, .. } = &self.state else {
            return false;
        };
        match written(request) {
            // An event tells when the connection is over.
            Ok(bytes) => letters.send(bytes).is_ok(),
            Err(error) => {
                debug!(%error, "a request is not sent");
                false
            }
        }
    }

    /// Asks who has a name, whose answer goes to the hub.
    pub fn look_up(&mut self, lookup: Lookup, hub: &mut PlayerHub) {
        let (Lookup::Find(name) | Lookup::Check { name, .. }) = &lookup;
        if self.say(&PlayerRequest::Find(name.clone())) {
            self.lookups.push(lookup);
        } else {
            hub.learn_name(lookup, LookupAnswer::Silent);
        }
    }

    /// Asks for the files of a prize, which come as an event.
    pub fn fetch(&self, request: PrizeRequest, told: &Sender<PeerEvent>) {
        let connection = match &self.state {
            LineState::Open { connection, .. } => Some(connection.clone()),
            LineState::Resting(_) | LineState::Calling => None,
        };
        let told = told.clone();
        tokio::spawn(async move {
            let files = match connection {
                Some(connection) => timeout(FETCH_TIME, fetched(&connection, &request))
                    .await
                    .ok()
                    .flatten(),
                None => None,
            };
            let fetched = ServerEvent::Fetched { request, files };
            // Nobody waits for it when the player has gone.
            let _ = told.send(PeerEvent::Server(fetched)).await;
        });
    }

    /// Uses what comes from the server, and gives why the player is not online any more if it tells it.
    pub fn hear(
        &mut self,
        event: ServerEvent,
        hub: &mut PlayerHub,
        told: &Sender<PeerEvent>,
        now: Duration,
    ) -> Result<Option<LinkNews>, LinkEnd> {
        match event {
            ServerEvent::Called(Ok(opening)) => {
                info!("the server is there again");
                let welcome = self.open(opening, told);
                self.catch_up();
                Ok(Some(LinkNews::Told(Box::new(ServerMessage::Welcome(welcome)))))
            }
            ServerEvent::Called(Err(ServerFault::Refused(refusal))) => Err(LinkEnd::TurnedAway(refusal)),
            ServerEvent::Called(Err(fault)) => {
                debug!("the server does not answer: {fault}");
                let rest = FIRST_REST * 2_u32.saturating_pow(self.failed);
                self.failed = self.failed.saturating_add(1);
                self.state = LineState::Resting(now + rest.min(LONGEST_REST));
                Ok(None)
            }
            ServerEvent::Said { line, message } if self.is_current(line) => self.listen(message, hub),
            ServerEvent::Gone { line } if self.is_current(line) => {
                info!("the server is not there any more");
                self.state = LineState::Resting(now + FIRST_REST);
                self.lost_at = Some(now);
                for lookup in self.lookups.drain(..) {
                    hub.learn_name(lookup, LookupAnswer::Silent);
                }
                Ok(None)
            }
            // What was on its way when the connection was lost.
            ServerEvent::Said { .. } | ServerEvent::Gone { .. } => Ok(None),
            ServerEvent::Fetched { request, files } => Ok(Some(LinkNews::Prize { request, files })),
        }
    }

    fn is_current(&self, line: usize) -> bool {
        matches!(&self.state, LineState::Open { connection, .. } if connection.stable_id() == line)
    }

    /// Tells the server everything that it may not have heard.
    fn catch_up(&self) {
        if let Some(friends) = self.sign_in.friends.clone() {
            self.say(&PlayerRequest::KeepFriends(friends));
        }
        self.say(&PlayerRequest::Lend(self.companions.clone()));
        for (number, report) in &self.reports {
            let (number, report) = (*number, *report);
            self.say(&PlayerRequest::Report { number, report });
        }
    }

    fn listen(&mut self, message: ServerMessage, hub: &mut PlayerHub) -> Result<Option<LinkNews>, LinkEnd> {
        match message {
            ServerMessage::TurnedAway(refusal) => return Err(LinkEnd::TurnedAway(refusal)),
            ServerMessage::Found { name, key } => {
                let answer = key.map_or(LookupAnswer::Unknown, LookupAnswer::Known);
                let is_asked = |lookup: &mut Lookup| {
                    let (Lookup::Find(asked) | Lookup::Check { name: asked, .. }) = lookup;
                    *asked == name
                };
                for lookup in self.lookups.extract_if(.., is_asked) {
                    hub.learn_name(lookup, answer);
                }
                return Ok(None);
            }
            ServerMessage::Judged(ref verdict) => {
                self.reports.remove(&verdict.number);
                hub.end_duel(verdict.number);
            }
            ServerMessage::Forgotten(number) => {
                self.reports.remove(&number);
                hub.end_duel(number);
            }
            _ => {}
        }
        Ok(Some(LinkNews::Told(Box::new(message))))
    }
}

/// Writes each message until nobody has any.
async fn write_all(mut sending: SendStream, mut posted: UnboundedReceiver<Vec<u8>>) {
    while let Some(bytes) = posted.recv().await {
        if let Err(error) = write_frame(&mut sending, &bytes).await {
            debug!(%error, "the server does not listen any more");
            return;
        }
    }
}

/// Tells everything that the server says, then that it has gone.
async fn read_all(line: usize, mut receiving: RecvStream, told: Sender<PeerEvent>) {
    let fault = loop {
        match next(&mut receiving).await {
            Ok(message) => {
                let said = ServerEvent::Said { line, message };
                if told.send(PeerEvent::Server(said)).await.is_err() {
                    return;
                }
            }
            Err(fault) => break fault,
        }
    };
    debug!("the server says nothing more: {fault}");
    // Nobody waits for it when the player has gone.
    let _ = told.send(PeerEvent::Server(ServerEvent::Gone { line })).await;
}

/// The files of a prize, unless the player cannot have them.
async fn fetched(connection: &Connection, request: &PrizeRequest) -> Option<PrizeFiles> {
    let (mut sending, mut receiving) = connection.open_bi().await.ok()?;
    write_frame(&mut sending, &written(request).ok()?).await.ok()?;
    let packed = receiving.read_to_end(PrizeFiles::LONGEST_PACKED).await.ok()?;
    if PrizeDigest::of(&packed) != request.digest {
        return None;
    }
    let files = PrizeFiles::unpack(&packed);
    files
        .inspect_err(|error| info!("a prize cannot be used: {error}"))
        .ok()
}
