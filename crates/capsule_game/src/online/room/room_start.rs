use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Context as _;
use capsule_content::definition::ServiceDefinition;
use capsule_content::library::SharedContent;
use capsule_content::modification::{CarriedModification, ContentChoices};
use capsule_network::account::PlayerName;
use capsule_network::game::GameLink;
use capsule_network::room::RoomPlace;
use capsule_network::service::Contest;
use capsule_screen::input::{PORT_COUNT, PortNames};
use capsule_screen::saved::{SavedData, SavedSlots};
use rhai::{Array, Dynamic, INT, Map};

use super::{RoomOrigin, SharedSetup, contest_arguments};
use crate::activity::{FirstActivity, GameSession, SharedGame, SharedStart};
use crate::online::shared::RoomContent;

const _: () = assert!(RoomPlace::COUNT <= PORT_COUNT, "each place needs its controller");

/// What a game that a party plays starts from.
#[derive(Debug)]
pub struct RoomStart {
    /// What ties this computer to the others.
    pub game: GameLink,
    /// Everybody who plays or is about to.
    pub names: BTreeMap<RoomPlace, PlayerName>,
    /// The longest way from one computer to another.
    pub trip: Duration,
    /// What the content makes of such a game.
    pub service: ServiceDefinition,
    /// What everybody plays with.
    pub content: RoomContent,
    /// Where the game begins.
    pub origin: RoomOrigin,
    /// The mods and the additions that everybody plays with.
    pub choices: ContentChoices,
    /// The mods in memory of everybody, each of them once, in the order they are loaded.
    pub carried: Vec<Arc<CarriedModification>>,
}

impl RoomStart {
    /// The battle that counts for the server, when this is what the game is for.
    pub const fn contest(&self) -> Option<&Contest> {
        match &self.origin {
            RoomOrigin::Start { contest, .. } => contest.as_ref(),
            RoomOrigin::Past { .. } => None,
        }
    }

    /// What the game starts with, next to the one of the player which goes on afterwards.
    ///
    /// Everybody plays in their own language and with their own disc, the rules being those of the edition of the first of the party.
    ///
    /// Each player has the controller and the save of their place.
    ///
    /// # Errors
    /// Fails when the content lacks something a battle needs.
    pub fn setup(&self, own: &GameSession, window: [u32; 2]) -> anyhow::Result<SharedSetup> {
        let own_place = self.game.place();
        // What a battle that counts for the server changes is not in the save.
        let is_contest = self.contest().is_some();
        let keeps = own_place == RoomPlace::HOST && !is_contest;
        let game = SharedGame {
            port: own_place.index(),
            instead: self.service.instead.clone(),
            keeper: keeps.then(|| own.keeper(self.service.shares.clone())),
            names: PortNames::default(),
            tells_past: !is_contest,
        };
        let start = match &self.origin {
            RoomOrigin::Start {
                seed,
                saves,
                notes,
                contest,
            } => {
                let arguments = self.arguments(notes, contest.as_ref());
                self.first(*seed, saves, arguments, game)
            }
            RoomOrigin::Past { session, .. } => SharedStart::late((**session).clone(), game),
        };
        let setup = own.shared(start, window);
        Ok(SharedSetup {
            setup: setup.context("the battles of the game")?,
            shared: SharedContent {
                edition: self.content.edition.clone(),
                text_length: self.service.text_length,
            },
            choices: self.choices.clone(),
            carried: self.carried.clone(),
            voices: self.content.voices.clone(),
        })
    }

    /// The first screen, which is told the same on every computer.
    fn first(
        &self,
        seed: u64,
        saves: &BTreeMap<RoomPlace, SavedData>,
        arguments: Map,
        game: SharedGame,
    ) -> SharedStart {
        for (place, name) in &self.names {
            game.names.give(place.index(), name.to_string());
        }
        let saved = |place: &RoomPlace| saves.get(place).cloned().unwrap_or_default();
        // Those who come late have a save too, which is empty until then.
        let mut others = RoomPlace::all().skip(1).map(|place| saved(&place));
        let first = self.service.contest.as_ref().filter(|_| self.contest().is_some());
        let first = first.unwrap_or(&self.service.first);
        SharedStart {
            first: FirstActivity::Screen {
                screen: first.clone(),
                arguments,
            },
            seed,
            saved: SavedSlots {
                player: saved(&RoomPlace::HOST).into(),
                guest: others.next().unwrap_or_default(),
                others: others.collect(),
            },
            game,
        }
    }

    /// What the first screen is told.
    fn arguments(&self, notes: &BTreeMap<RoomPlace, Dynamic>, contest: Option<&Contest>) -> Map {
        let player = |(place, name): (&RoomPlace, &PlayerName)| {
            let port = INT::try_from(place.index()).unwrap_or_default();
            let fields: [(_, Dynamic); 3] = [
                ("port".into(), port.into()),
                ("name".into(), name.to_string().into()),
                ("note".into(), notes.get(place).cloned().unwrap_or_default()),
            ];
            Dynamic::from_map(Map::from(fields))
        };
        let players: Array = self.names.iter().map(player).collect();
        let mut arguments = Map::from([("players".into(), players.into())]);
        if let Some(contest) = contest {
            arguments.insert("contest".into(), contest_arguments(contest).into());
        }
        arguments
    }
}
