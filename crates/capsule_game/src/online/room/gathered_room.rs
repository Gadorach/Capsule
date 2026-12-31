use std::collections::BTreeMap;
use std::time::Duration;

use anyhow::Context as _;
use capsule_content::definition::ServiceDefinition;
use capsule_content::modification::ContentChoices;
use capsule_network::account::PublicKey;
use capsule_network::game::{GameLink, GameNews};
use capsule_network::message::{GamePast, SharedData};
use capsule_network::party::PartyState;
use capsule_network::room::RoomPlace;
use capsule_network::service::Contest;

use super::{RoomOrigin, RoomStart};
use crate::online::shared::{RoomContent, RoomOffer, RoomPast, note_value};

/// A game of the party before the player plays, while everybody brings what the others need.
#[derive(Debug)]
pub struct GatheredRoom {
    game: GameLink,
    offers: BTreeMap<RoomPlace, SharedData>,
    /// The mods and the additions that everybody plays with.
    choices: ContentChoices,
}

/// What becomes of a game that is about to start.
#[derive(Debug)]
pub enum GatheringStep {
    /// Somebody is still awaited.
    Waits(GatheredRoom),
    /// The player plays.
    Starts(Box<RoomStart>),
    /// Somebody has left before the start.
    IsOver,
    /// What somebody has brought cannot be used.
    Failed(anyhow::Error),
}

/// Somebody who starts to play.
struct Starter {
    place: RoomPlace,
    key: PublicKey,
    offer: RoomOffer,
}

impl GatheredRoom {
    /// Brings what the others need from this computer.
    pub fn new(game: GameLink, offer: SharedData, choices: ContentChoices) -> Self {
        game.bring(offer.clone());
        let offers = BTreeMap::from([(game.place(), offer)]);
        Self {
            game,
            offers,
            choices,
        }
    }

    /// Hears what the others bring, `party` telling who they are.
    pub fn follow(
        mut self,
        service: &ServiceDefinition,
        contest: Option<Contest>,
        party: &PartyState,
    ) -> GatheringStep {
        let start = loop {
            match self.game.poll() {
                Ok(None) => return GatheringStep::Waits(self),
                Ok(Some(GameNews::Brought { place, data })) => {
                    self.offers.insert(place, data);
                }
                Ok(Some(GameNews::Starting { trip })) => {
                    break match self.starters(party) {
                        Ok(Some(starters)) => self.start(service, contest, trip, starters),
                        Ok(None) => return GatheringStep::IsOver,
                        Err(error) => Err(error),
                    };
                }
                Ok(Some(GameNews::Past { past, trip })) => break self.take_up(service, *past, trip),
                // Nobody plays before the start.
                Ok(Some(
                    GameNews::Played { .. }
                    | GameNews::Compared { .. }
                    | GameNews::Entered { .. }
                    | GameNews::PastTold,
                )) => {}
                Ok(Some(GameNews::Left { .. } | GameNews::Cancelled)) | Err(_) => {
                    return GatheringStep::IsOver;
                }
            }
        };
        start.map_or_else(GatheringStep::Failed, |start| {
            GatheringStep::Starts(Box::new(start))
        })
    }

    /// What everybody has brought, or nothing when somebody is not there any more.
    fn starters(&self, party: &PartyState) -> anyhow::Result<Option<Vec<Starter>>> {
        let mut starters = Vec::new();
        for player in self.game.players() {
            let member = party.members.iter().find(|member| member.name == player.name);
            // A game only starts once everybody has given their part.
            let (Some(member), Some(offer)) = (member, self.offers.get(&player.place)) else {
                return Ok(None);
            };
            let offer = RoomOffer::unpack(offer).with_context(|| format!("what {} brings", player.name))?;
            starters.push(Starter {
                place: player.place,
                key: member.key,
                offer,
            });
        }
        Ok(Some(starters))
    }

    fn start(
        self,
        service: &ServiceDefinition,
        contest: Option<Contest>,
        trip: Duration,
        starters: Vec<Starter>,
    ) -> anyhow::Result<RoomStart> {
        let host = starters.iter().find(|starter| starter.place == RoomPlace::HOST);
        let host = &host.context("the game has no host")?.offer;
        let mut voices = starters.iter().map(|starter| &starter.offer.voices);
        let voices = voices.try_fold(host.voices.clone(), |longest, voices| longest.longest(voices));
        let mut content = RoomContent {
            edition: host.edition.clone(),
            voices: voices.context("the voices of everybody")?,
            gifts: host.gifts.clone(),
            prizes: Vec::new(),
        };
        let seed = host.seed;
        let (mut saves, mut notes) = (BTreeMap::new(), BTreeMap::new());
        for Starter { place, key, offer } in starters {
            let prizes = offer.prizes.into_iter();
            content.prizes.extend(prizes.map(|prize| (key, prize)));
            saves.insert(place, offer.saved);
            notes.insert(place, note_value(&offer.note));
        }
        let origin = RoomOrigin::Start {
            seed,
            saves,
            notes,
            contest,
        };
        Ok(self.play(service, trip, content, origin))
    }

    /// Goes on from where the others were.
    fn take_up(
        self,
        service: &ServiceDefinition,
        mut game: GamePast,
        trip: Duration,
    ) -> anyhow::Result<RoomStart> {
        let past = RoomPast::unpack(&game.data)?;
        let offer = self.offers.get(&self.game.place());
        let offer = offer.context("the player has brought nothing")?.clone();
        // It takes room, and nobody needs it any more.
        game.data = SharedData::default();
        let origin = RoomOrigin::Past {
            game: Box::new(game),
            session: Box::new(past.session),
            sounds: past.sounds,
            offer,
        };
        Ok(self.play(service, trip, past.content, origin))
    }

    fn play(
        self,
        service: &ServiceDefinition,
        trip: Duration,
        content: RoomContent,
        origin: RoomOrigin,
    ) -> RoomStart {
        let players = self.game.players().iter();
        RoomStart {
            names: players
                .map(|player| (player.place, player.name.clone()))
                .collect(),
            game: self.game,
            trip,
            service: service.clone(),
            content,
            origin,
            choices: self.choices,
            carried: Vec::new(),
        }
    }
}
