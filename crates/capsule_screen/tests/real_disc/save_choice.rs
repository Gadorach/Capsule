//! The choice of the save between the title and the campaign.

use capsule_screen::input::ScreenButton;
use capsule_screen::player::{ScreenOpening, ScreenRequest};
use capsule_screen::saved::{PlayerSaves, SaveNumber, SavedSlots};
use capsule_screen::shelf::SceneShelf;
use rhai::Map;

use super::screen_run::{ScreenRun, saved_with, script_value, shelves};

const SCREEN: &str = "save_choice";
const CAMPAIGN: &str = "campaign";
const OPTIONS: &str = "options";
/// Ticks the screen takes to open, and to go away.
const READY: usize = 60;
/// Ticks from a box to the next one.
const SLIDE: usize = 60;
const KEPT: &str = r#"#{
    name: "A",
    clears: 0,
    level: 0,
    replay: (),
    owned: [#{ number: 1, borg: "pl0615", colour: "normal", level: 0, experience: 0, is_new: false }],
    stored: [],
    crystals: [],
    next_number: 2,
    forces: [],
    force: 0,
}"#;

fn number(number: i64) -> SaveNumber {
    number.try_into().expect("a number")
}

/// Two saves, the first one being played with and knowing the options.
fn saves() -> SavedSlots {
    let first = saved_with(CAMPAIGN, KEPT);
    first.set(OPTIONS.to_owned(), script_value("#{ music: 7 }"));
    let second = saved_with(CAMPAIGN, KEPT);
    SavedSlots {
        player: PlayerSaves::new([(number(1), first), (number(2), second)].into(), number(1)),
        ..SavedSlots::default()
    }
}

fn open(shelf: &SceneShelf, saved: &SavedSlots) -> ScreenRun {
    let mut arguments = Map::new();
    arguments.insert("port".into(), 2_i64.into());
    let mut run = ScreenRun::begin(
        shelf,
        ScreenOpening {
            arguments,
            saved: saved.clone(),
            ..ScreenOpening::new(SCREEN.parse().expect("a valid name"), 1)
        },
    );
    run.wait(READY);
    run
}

/// The screen that opens once a button was pressed.
fn leave(mut run: ScreenRun, button: ScreenButton) -> (String, Map) {
    run.press(button);
    run.wait(READY * 2);
    let Some(ScreenRequest::Open { screen, arguments }) = run.request else {
        panic!("the screen stays");
    };
    (screen.to_string(), arguments)
}

#[test]
fn a_player_without_any_campaign_goes_on_at_once() {
    for shelf in shelves() {
        let saved = SavedSlots::default();
        let run = open(shelf, &saved);
        let Some(ScreenRequest::Open { screen, arguments }) = run.request else {
            panic!("the screen stays");
        };
        assert_eq!(screen.as_str(), "story");
        assert_eq!(arguments["port"].as_int(), Ok(2));
        assert_eq!(saved.player.number(), number(1));
    }
}

#[test]
fn the_next_box_is_the_second_save_and_keeps_the_options() {
    for shelf in shelves() {
        let saved = saves();
        let mut run = open(shelf, &saved);
        run.press(ScreenButton::Right);
        run.wait(SLIDE);
        let (screen, _) = leave(run, ScreenButton::Confirm);
        assert_eq!(screen, "story");
        assert_eq!(saved.player.number(), number(2));
        assert!(saved.player.chosen().get(CAMPAIGN).is_some());
        let options = saved.player.chosen().get(OPTIONS).expect("the options");
        assert_eq!(options.cast::<Map>()["music"].as_int(), Ok(7));
    }
}

#[test]
fn the_last_box_is_a_new_save() {
    for shelf in shelves() {
        let saved = saves();
        let mut run = open(shelf, &saved);
        run.press(ScreenButton::Left);
        run.wait(SLIDE);
        leave(run, ScreenButton::Confirm);
        assert_eq!(saved.player.number(), number(3));
        assert!(saved.player.chosen().get(CAMPAIGN).is_none());
        let first = saved.player.numbered(number(1)).expect("the first save");
        assert!(first.get(CAMPAIGN).is_some());
    }
}

#[test]
fn leaving_keeps_the_save_that_was_played_with() {
    for shelf in shelves() {
        let saved = saves();
        let mut run = open(shelf, &saved);
        run.press(ScreenButton::Right);
        run.wait(SLIDE);
        let (screen, _) = leave(run, ScreenButton::Cancel);
        assert_eq!(screen, "title");
        assert_eq!(saved.player.number(), number(1));
    }
}
