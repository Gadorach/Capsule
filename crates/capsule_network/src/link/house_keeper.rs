use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use tokio::sync::mpsc;
use tokio::time::sleep;
use tracing::{debug, info};

use super::HouseGuest;
use super::farewell::Farewell;
use super::peer_event::{Heard, Opening, PeerEvent};
use super::peer_line::PeerLine;
use super::{LIVELY_REST, MEASURE_TIME, QUIET_REST};
use crate::account::PublicKey;
use crate::hub::PartyHouse;

/// Most things that wait to be heard, the computers that say them waiting too.
const WAITING_EVENTS: usize = 1024;
/// Most players who are there at once, the next ones keeping their parties by themselves.
const MOST_PLAYERS: usize = 1000;

/// What talks to the computers of those whose parties a server keeps.
#[derive(Debug)]
pub struct HouseKeeper {
    house: PartyHouse,
    lines: BTreeMap<PublicKey, PeerLine>,
    guests: mpsc::Receiver<HouseGuest>,
    events: mpsc::Receiver<PeerEvent>,
    /// What the events are told to.
    told: mpsc::Sender<PeerEvent>,
    started_at: Instant,
    measured_at: Duration,
}

impl HouseKeeper {
    /// Keeps no party yet, on a server that the computers know by a key and to which the guests come.
    #[must_use]
    pub fn new(id: PublicKey, guests: mpsc::Receiver<HouseGuest>) -> Self {
        let (told, events) = mpsc::channel(WAITING_EVENTS);
        Self {
            house: PartyHouse::new(id),
            lines: BTreeMap::new(),
            guests,
            events,
            told,
            started_at: Instant::now(),
            measured_at: Duration::ZERO,
        }
    }

    fn now(&self) -> Duration {
        self.started_at.elapsed()
    }

    /// Goes on until no guest can come any more, then tells those who are there that it is over.
    pub async fn run(mut self) {
        loop {
            self.advance();
            let rest = if self.house.is_playing() {
                LIVELY_REST
            } else {
                QUIET_REST
            };
            let event = tokio::select! {
                guest = self.guests.recv() => match guest {
                    Some(guest) => {
                        self.welcome(guest);
                        None
                    }
                    None => break,
                },
                event = self.events.recv() => event,
                () = sleep(rest) => None,
            };
            let mut next = event;
            while let Some(event) = next {
                self.hear(event);
                next = self.events.try_recv().ok();
            }
        }
        for line in self.lines.values() {
            line.close(Farewell::Gone);
        }
    }

    /// Does what the moment asks for, and says everything that has to be.
    fn advance(&mut self) {
        let now = self.now();
        if now.saturating_sub(self.measured_at) >= MEASURE_TIME {
            self.measured_at = now;
            for (player, line) in &self.lines {
                if let Some(round_trip) = line.round_trip() {
                    self.house.measure(player, round_trip);
                }
            }
        }
        for (player, update) in self.house.play(now) {
            if let Some(line) = self.lines.get(&player) {
                line.repeat(&update);
            }
        }
        for (player, message) in self.house.take_letters() {
            if self.lines.get(&player).is_some_and(|line| !line.say(&message)) {
                info!(%player, "a player does not listen any more");
                self.hang_up(&player, Farewell::Fault);
            }
        }
    }

    /// Lets a player in, whose former computer is not listened to any more.
    fn welcome(&mut self, guest: HouseGuest) {
        let HouseGuest {
            name,
            connection,
            sending,
            receiving,
        } = guest;
        let player = PublicKey::new(*connection.remote_id().as_bytes());
        self.hang_up(&player, Farewell::Elsewhere);
        if self.lines.len() >= MOST_PLAYERS {
            connection.close(Farewell::Gone.code(), &[]);
            return;
        }
        debug!(%name, "a player comes to play");
        let opening = Opening {
            peer: player,
            is_own: false,
            connection,
            sending,
            receiving,
        };
        let line = PeerLine::open(opening, self.now(), self.told.clone());
        self.lines.insert(player, line);
        self.house.enter(player, name);
    }

    /// Uses what comes from a player.
    fn hear(&mut self, event: PeerEvent) {
        let PeerEvent::Heard { peer, line, said } = event else {
            return;
        };
        let known = self.lines.get_mut(&peer);
        if !known.is_some_and(|known| known.take(line)) {
            return;
        }
        let heard = match said {
            Heard::Message(message) => self.house.hear(peer, message, self.now()),
            Heard::Update(update) => self.house.follow(&peer, update),
            Heard::Nonsense => {
                info!(player = %peer, "a player says something that means nothing");
                self.hang_up(&peer, Farewell::Fault);
                return;
            }
            Heard::End(farewell) => {
                debug!(player = %peer, ?farewell, "a player has gone");
                self.hang_up(&peer, Farewell::Gone);
                return;
            }
        };
        if let Err(fault) = heard {
            info!(player = %peer, %fault, "a player is not listened to any more");
            self.hang_up(&peer, Farewell::Fault);
        }
    }

    /// Ends the connection with a player.
    fn hang_up(&mut self, player: &PublicKey, farewell: Farewell) {
        if let Some(line) = self.lines.remove(player) {
            line.close(farewell);
        }
        self.house.leave(player);
    }
}
