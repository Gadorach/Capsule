//! The trade between two saves: what is offered, the answers, the exchange and what it completes.

use capsule_screen::input::ScreenButton;
use capsule_screen::player::ScreenRequest;
use capsule_screen::saved::{SavedData, SavedSlots};
use capsule_screen::shelf::SceneShelf;
use rhai::{Array, INT, Map};

use super::local_players::LocalPlayers;
use super::screen_run::{ScreenRun, saved_with, shelves};

const TRADE: &str = "trade";
const CAMPAIGN: &str = "campaign";
/// Ticks of the opening, then of the wait for each player.
const OPENING: usize = 60;
/// Ticks a side takes to show something else.
const FLIP: usize = 20;
/// Ticks before the question, and those of the answer.
const ANSWER: usize = 40;
/// A player with a leader, a borg of the only force and a free one.
const PLAYER: &str = r#"#{
    name: "A",
    owned: [
        #{ number: 1, borg: "pl0615", colour: "normal", level: 2, experience: 40, is_new: false },
        #{ number: 2, borg: "pl0001", colour: "normal", level: 0, experience: 0, is_new: false },
        #{ number: 3, borg: "pl0200", colour: "normal", level: 4, experience: 900, is_new: false },
    ],
    stored: [],
    crystals: [#{ number: 4, borg: "BORG", colour: "gold", part: 1, is_new: false }],
    next_number: 5,
    forces: [#{ name: "A", units: [2] }],
    force: 0,
}"#;
/// The other player, whose part completes a borg of the first one.
const GUEST: &str = r#"#{
    name: "B",
    owned: [#{ number: 1, borg: "pl0615", colour: "normal", level: 0, experience: 0, is_new: false }],
    stored: [],
    crystals: [#{ number: 2, borg: "BORG", colour: "gold", part: 2, is_new: false }],
    next_number: 3,
    forces: [],
    force: 0,
}"#;

/// A borg made of two parts.
fn borg_of_two_parts(shelf: &SceneShelf) -> String {
    let library = shelf.library();
    let recipes = &library.free_tables[&"borg_recipes".parse().expect("a valid name")].values;
    let mut borgs = recipes.iter().filter(|(borg, recipe)| {
        let is_known = borg.parse().is_ok_and(|borg| library.borgs.contains_key(&borg));
        is_known && recipe["parts"].as_integer() == Some(2)
    });
    borgs.next().expect("a borg of two parts").0.clone()
}

fn saves(shelf: &SceneShelf) -> SavedSlots {
    let borg = borg_of_two_parts(shelf);
    SavedSlots {
        player: saved_with(CAMPAIGN, &PLAYER.replace("BORG", &borg)).into(),
        guest: saved_with(CAMPAIGN, &GUEST.replace("BORG", &borg)),
        ..SavedSlots::default()
    }
}

/// Both players are on their first list.
fn both_there(shelf: &SceneShelf, saved: SavedSlots) -> LocalPlayers {
    let run = ScreenRun::open_with_guest(shelf, TRADE, saved, Map::new());
    let mut players = LocalPlayers::open(run, 2, OPENING);
    players.press(&[0], ScreenButton::Confirm, FLIP);
    players.press(&[1], ScreenButton::Confirm, FLIP);
    players
}

fn kept(saved: &SavedData) -> Map {
    saved.get(CAMPAIGN).expect("a campaign is kept").cast()
}

/// What a player owns of a kind, by name, with its level when it has one.
fn things(saved: &SavedData, kind: &str) -> Vec<(String, INT)> {
    let things: Array = kept(saved)[kind].clone().cast();
    let named = things.into_iter().map(|thing| {
        let thing: Map = thing.cast();
        let level = thing
            .get("level")
            .map_or(0, |level| level.as_int().expect("a level"));
        (thing["borg"].to_string(), level)
    });
    named.collect()
}

/// The place in the order of the disc of the borg that a player can give.
fn go_to_free_borg(players: &mut LocalPlayers) {
    // The leader and the borg of the force are refused, whatever the names of the language are.
    for _ in 0..2 {
        players.press(&[0], ScreenButton::Confirm, 1);
        players.press(&[0], ScreenButton::Down, 1);
    }
    players.press(&[0], ScreenButton::Confirm, 1);
}

#[test]
fn both_players_agree_and_exchange_what_they_offer() {
    for shelf in shelves() {
        let mut players = both_there(shelf, saves(shelf));
        go_to_free_borg(&mut players);
        for _ in 0..2 {
            players.press(&[1], ScreenButton::Next, FLIP);
        }
        players.press(&[1], ScreenButton::Confirm, 1);
        players.press(&[0, 1], ScreenButton::Start, ANSWER);
        players.press(&[0, 1], ScreenButton::Left, 1);
        players.press(&[0, 1], ScreenButton::Confirm, ANSWER);

        let borg = borg_of_two_parts(shelf);
        let Some(ScreenRequest::Visit { screen, .. }) = players.run.request.take() else {
            panic!("the completed borg is not shown");
        };
        assert_eq!(screen.as_str(), "campaign_rewards");
        let owned = things(&players.run.saved, "owned");
        assert_eq!(
            owned,
            [("pl0615".to_owned(), 2), ("pl0001".to_owned(), 0), (borg, 0)]
        );
        assert!(things(&players.run.saved, "crystals").is_empty());
        assert_eq!(
            things(&players.run.guest, "owned"),
            [("pl0615".to_owned(), 0), ("pl0200".to_owned(), 4)]
        );
        assert!(things(&players.run.guest, "crystals").is_empty());

        players.wait(FLIP);
        players.press(&[0], ScreenButton::Confirm, FLIP);
        players.press(&[0], ScreenButton::Cancel, OPENING);
        assert_eq!(players.next_screen().0, "title");
    }
}

#[test]
fn nothing_changes_until_both_players_agree() {
    for shelf in shelves() {
        let saved = saves(shelf);
        let before = things(&saved.player.chosen(), "owned");
        let mut players = both_there(shelf, saved);
        go_to_free_borg(&mut players);
        players.press(&[0, 1], ScreenButton::Start, ANSWER);
        players.press(&[0], ScreenButton::Left, 1);
        players.press(&[0], ScreenButton::Confirm, ANSWER);
        // The first answer is no.
        players.press(&[1], ScreenButton::Confirm, ANSWER);
        assert!(players.run.request.is_none());
        assert_eq!(things(&players.run.saved, "owned"), before);
        assert_eq!(things(&players.run.guest, "owned").len(), 1);
    }
}

#[test]
fn a_player_without_a_save_starts_with_the_usual_borgs() {
    for shelf in shelves() {
        let saved = SavedSlots::from(saved_with(CAMPAIGN, PLAYER));
        assert!(saved.guest.get(CAMPAIGN).is_none());
        let players = both_there(shelf, saved);
        assert!(!things(&players.run.guest, "owned").is_empty());
        assert_eq!(kept(&players.run.guest)["is_begun"].as_bool(), Ok(false));
    }
}
