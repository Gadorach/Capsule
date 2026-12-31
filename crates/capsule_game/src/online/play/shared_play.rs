use std::collections::BTreeMap;
use std::time::Instant;

use anyhow::Context as _;
use capsule_content::definition::ServiceDefinition;
use capsule_network::account::PlayerName;
use capsule_network::game::{GameLink, GameNews, OthersLost};
use capsule_network::lockstep::{DigestWatch, InputDelay, Lockstep, PlacePlay};
use capsule_network::message::{GamePast, SharedData, StateDigest};
use capsule_network::room::RoomPlace;
use tracing::{info, warn};

use super::RoomNotice;
use super::entrance::Entrance;
use super::late_player::LatePlayer;
use super::untold_past::UntoldPast;
use crate::activity::{GameSession, TickOutcome};
use crate::audio::GameSounds;
use crate::battle::{TickInputs, ViewAim};
use crate::input::{ControlPorts, ControlState};
use crate::online::room::{RoomEnd, RoomOrigin, RoomStart};
use crate::online::shared::{PlayerTick, RoomContent, RoomOffer, RoomPast};

/// Ticks between two states that the computers compare.
const COMPARED_TICKS: u32 = 120;

/// Makes the game of this computer go on with the same inputs as those of the others.
#[derive(Debug)]
pub struct SharedPlay {
    game: GameLink,
    names: BTreeMap<RoomPlace, PlayerName>,
    service: ServiceDefinition,
    content: RoomContent,
    lockstep: Lockstep,
    watch: DigestWatch,
    /// What those who come late have brought.
    offers: BTreeMap<RoomPlace, SharedData>,
    /// Those who play from a tick that has not come yet.
    entrances: Vec<Entrance>,
    /// How far the player is when they come late, until they play with the others.
    late: Option<LatePlayer>,
    /// Where those who come late take the game up, as long as this computer has not told it.
    untold: Option<UntoldPast>,
    /// Whether the game is a battle that counts for the server.
    is_contest: bool,
    /// What has happened since the last time it was asked for.
    notices: Vec<RoomNotice>,
}

impl SharedPlay {
    /// Starts with everybody or where the others were, the game going on at some ticks in a second.
    pub fn new(start: RoomStart, tick_rate: u32) -> Self {
        let is_contest = start.contest().is_some();
        let RoomStart {
            game,
            names,
            trip,
            service,
            content,
            origin,
            ..
        } = start;
        let own = game.place();
        let delay = InputDelay::new(trip, tick_rate);
        info!(delay = delay.ticks(), "the computers play together");
        let mut offers = BTreeMap::new();
        let (lockstep, late) = match origin {
            RoomOrigin::Start { .. } => {
                let others = names.keys().copied().filter(|place| *place != own);
                (Lockstep::new(own, others, delay), None)
            }
            RoomOrigin::Past { game, offer, .. } => {
                offers.insert(own, offer);
                let late = LatePlayer::new(game.tick);
                (Lockstep::taken_up(own, &game, delay), Some(late))
            }
        };
        Self {
            game,
            names,
            service,
            content,
            lockstep,
            watch: DigestWatch::default(),
            offers,
            entrances: Vec::new(),
            late,
            untold: None,
            is_contest,
            notices: Vec::new(),
        }
    }

    /// Share of what the others had played that has been played again, from 0 to 1, or nothing once the player plays with them.
    pub fn progress(&self) -> Option<f32> {
        let late = self.late?;
        Some(late.progress(self.lockstep.tick(), self.lockstep.known()))
    }

    /// Place of the player, which is the one of their controller.
    pub const fn port(&self) -> usize {
        self.game.place().index()
    }

    /// Hears what the others do.
    ///
    /// The player goes on alone once nobody is heard any more.
    ///
    /// # Errors
    /// Fails when the game of somebody is not the same any more, or when it is over before the player has come.
    pub fn follow(&mut self) -> Result<(), RoomEnd> {
        loop {
            match self.game.poll() {
                Ok(None) => return Ok(()),
                Ok(Some(GameNews::Played { place, frames })) => self.lockstep.receive(place, frames),
                Ok(Some(GameNews::Compared { place, state })) => self.watch.hear(place, state)?,
                Ok(Some(GameNews::Left { place, ticks })) => {
                    info!(place = place.index(), ticks, "a player has left");
                    self.lockstep.leave(place, ticks);
                    self.notices
                        .extend(self.names.remove(&place).map(RoomNotice::Left));
                }
                Ok(Some(GameNews::Brought { place, data })) => {
                    self.offers.insert(place, data);
                }
                Ok(Some(GameNews::Entered { place, name, tick })) => {
                    self.lockstep.enter(place, tick);
                    self.entrances.push(Entrance { place, name, tick });
                }
                Ok(Some(GameNews::PastTold)) => {
                    self.late.iter_mut().for_each(LatePlayer::hear_all);
                }
                // The player has started.
                Ok(Some(GameNews::Past { .. } | GameNews::Starting { .. } | GameNews::Cancelled)) => {}
                Err(OthersLost) if self.late.is_some() => return Err(RoomEnd::TooLate),
                Err(OthersLost) => {
                    self.lose_others();
                    return Ok(());
                }
            }
        }
    }

    /// Goes on alone for good.
    fn lose_others(&mut self) {
        self.lockstep.leave_others();
        if self.names.len() > 1 {
            warn!("the others are not heard any more");
            self.notices.push(RoomNotice::Lost);
            let own = self.game.place();
            self.names.retain(|place, _| *place == own);
        }
    }

    /// Runs the next tick at a moment, once everybody has told what they do during it.
    ///
    /// # Errors
    /// Fails when the game cannot go on.
    pub fn run(
        &mut self,
        session: &mut GameSession,
        state: ControlState,
        now: Instant,
    ) -> Result<TickOutcome, RoomEnd> {
        self.let_in(session)?;
        if self.lockstep.wants_own() {
            let tick = PlayerTick {
                state,
                aim: self.aim(session, state)?,
            };
            let frame = tick.write().context("what the player does")?;
            while self.lockstep.wants_own() {
                self.game.play(frame.clone());
                self.lockstep.give_own(frame.clone());
            }
        }
        let Some(played) = self.lockstep.advance(now) else {
            return Ok(TickOutcome::Awaited);
        };
        let inputs = together(session, &played)?;
        session.advance(&inputs)?;
        Ok(TickOutcome::Run)
    }

    /// Lets those play who do from the next tick on.
    fn let_in(&mut self, session: &mut GameSession) -> Result<(), RoomEnd> {
        let known = self.lockstep.known();
        if self.late.as_mut().is_some_and(|late| late.arrives(known)) {
            self.game.arrive();
        }
        let next = self.lockstep.tick();
        let own = self.game.place();
        for Entrance { place, name, .. } in self.entrances.extract_if(.., |entrance| entrance.tick <= next) {
            let offer = self.offers.remove(&place).map(|offer| RoomOffer::unpack(&offer));
            // Every computer reads the same thing, which is nothing when it has no meaning.
            let saved = offer.and_then(|offer| {
                let offer = offer.inspect_err(|error| warn!(%name, "nothing is known of a player: {error}"));
                offer.ok().map(|offer| offer.saved)
            });
            info!(place = place.index(), tick = next, "a player comes into the game");
            session.enter(place.index(), name.to_string(), &saved.unwrap_or_default())?;
            if place == own {
                self.late = None;
            } else if self.late.is_none() {
                self.notices.push(RoomNotice::Entered(name.clone()));
            }
            self.names.insert(place, name);
        }
        Ok(())
    }

    /// Tells where those who come late take the game up, once the last tick has changed it.
    ///
    /// Only the first of those who play tells it, and the next one does as soon as the first one has left.
    pub fn tell_past(&mut self, session: &mut GameSession, sounds: &GameSounds) {
        if let Some(past) = session.take_past() {
            self.untold = Some(UntoldPast {
                session: *past,
                sounds: sounds.past(),
                tick: self.lockstep.tick(),
                places: self.lockstep.past(),
            });
        }
        let is_first = self.names.keys().next() == Some(&self.game.place());
        if !is_first || self.late.is_some() {
            return;
        }
        let Some(untold) = self.untold.take() else {
            return;
        };
        let UntoldPast {
            session,
            sounds,
            tick,
            places,
        } = untold;
        let screen = session.screen.clone();
        let past = RoomPast {
            content: self.content.clone(),
            session,
            sounds,
        };
        let seats = self.service.seats(&screen);
        let told = if seats > 0 {
            past.pack()
        } else {
            Ok(SharedData::default())
        };
        let told = told.inspect_err(|error| warn!(%screen, "nobody can come late: {error}"));
        self.game.keep(GamePast {
            seats: if told.is_ok() { seats } else { 0 },
            data: told.unwrap_or_default(),
            tick,
            places,
        });
    }

    /// What the view of the player changes in what the player asks for.
    fn aim(&self, session: &mut GameSession, state: ControlState) -> Result<ViewAim, RoomEnd> {
        let mut ports = ControlPorts::default();
        if let Some(port) = ports.plug(self.port()) {
            *port = state;
        }
        let inputs = session.inputs(&ports)?;
        let own = inputs.aims.into_iter();
        let mut own = own.filter(|(control, _)| control.ports().contains(&self.port()));
        Ok(own.next().map(|(_, aim)| aim).unwrap_or_default())
    }

    /// Compares the game with those of the others from time to time, once a tick has run.
    ///
    /// # Errors
    /// Fails when somebody does not have the same.
    pub fn compare(&mut self, session: &GameSession) -> Result<(), RoomEnd> {
        let tick = self.lockstep.tick();
        if self.late.is_some() || self.lockstep.is_alone() || !tick.is_multiple_of(COMPARED_TICKS) {
            return Ok(());
        }
        let state = StateDigest {
            tick,
            digest: session.digest(),
        };
        self.game.compare(state);
        self.watch.tell(state)?;
        Ok(())
    }

    /// Whether the other player of a battle that counts for the server has left it, and everything they have done is played.
    pub fn is_deserted(&self) -> bool {
        self.is_contest && self.lockstep.is_alone()
    }

    /// Whether the game is a battle that counts for the server, which whoever leaves loses.
    pub const fn is_contest(&self) -> bool {
        self.is_contest
    }

    /// Those who are awaited for the next tick.
    pub fn awaited(&self) -> impl Iterator<Item = &PlayerName> {
        let others = self
            .lockstep
            .awaited()
            .filter(|place| *place != self.game.place());
        others.filter_map(|place| self.names.get(&place))
    }

    /// Takes what has happened to the others since the last call.
    pub fn take_notices(&mut self) -> Vec<RoomNotice> {
        std::mem::take(&mut self.notices)
    }
}

/// What everybody gives for a tick, each view being the one of its player.
fn together(
    session: &mut GameSession,
    played: &BTreeMap<RoomPlace, PlacePlay>,
) -> Result<TickInputs, RoomEnd> {
    let mut controls = ControlPorts::default();
    let mut aims = BTreeMap::new();
    for (place, play) in played {
        let tick = match play {
            PlacePlay::Quiet => PlayerTick::default(),
            PlacePlay::Frame(frame) => PlayerTick::read(frame),
            // The controller is not there any more.
            PlacePlay::Gone => continue,
        };
        if let Some(port) = controls.plug(place.index()) {
            *port = tick.state;
        }
        aims.insert(place.index(), tick.aim);
    }
    let mut inputs = session.inputs(&controls)?;
    for (control, aim) in &mut inputs.aims {
        let given = control.ports().find_map(|port| aims.get(&port));
        *aim = given.copied().unwrap_or_default();
    }
    Ok(inputs)
}
