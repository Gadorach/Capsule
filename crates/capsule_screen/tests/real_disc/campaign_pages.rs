//! The screens the campaign only shows at some moments: the first lesson, a full stock and the records.

use capsule_content::definition::common::DefinitionId;
use capsule_screen::input::ScreenButton;
use capsule_screen::player::ScreenRequest;
use capsule_screen::saved::SavedData;
use capsule_screen::shelf::SceneShelf;
use rhai::Map;

use super::screen_run::{ScreenRun, saved_with, script_value, shelves};

const CAMPAIGN: &str = "campaign";
const GARAGE: &str = "garage";
const FULL_STOCK: &str = "full_stock";
const RECORDS: &str = "campaign_records";
const READY: usize = 120;
/// Ticks between two buttons.
const BEAT: usize = 10;
/// Ticks the player goes on for, at most, to leave a screen.
const LONGEST: usize = 6000;
/// Borgs the player can own.
const MOST_BORGS: usize = 2200;
const BEGUN: &str = r#"#{
    name: "AB",
    level: 0,
    is_begun: true,
    is_over: false,
    battles: 5,
    losses: 1,
    owned: [
        #{ number: 1, borg: "pl0615", colour: "normal", level: 2, experience: 40, is_new: false },
        #{ number: 2, borg: "pl0001", colour: "normal", level: 0, experience: 0, is_new: false },
    ],
    next_number: 3,
    forces: [#{ name: "A", units: [2, 1] }],
    force: 0,
}"#;
const FINISHED: &str = r#"#{
    level: 0,
    clears: 0,
    is_over: false,
    companions: [],
    joined: [],
    records: #{
        ticks: 1754321,
        borgs: 87,
        parts: 1234,
        battles: #{ won: 133, lost: 21 },
        won: #{ "1": 3, "2": 14 },
        lost: #{ "4": 4 },
        beside: #{ "3": 40, "1": 10 },
    },
}"#;

fn open(shelf: &SceneShelf, screen: &str, saved: &SavedData, arguments: &str) -> ScreenRun {
    ScreenRun::open(shelf, screen, saved, script_value(arguments).cast::<Map>())
}

/// Presses some buttons in turn until the screen asks for something.
fn press_until_request(run: &mut ScreenRun, buttons: &[ScreenButton]) -> ScreenRequest {
    for &button in buttons.iter().cycle().take(LONGEST / BEAT) {
        if let Some(request) = run.request.take() {
            return request;
        }
        run.press(button);
        run.wait(BEAT);
    }
    panic!("the screen never ends");
}

#[test]
fn the_first_visit_of_the_garage_teaches_the_forces() {
    for shelf in shelves() {
        let saved = saved_with(CAMPAIGN, BEGUN);
        let mut run = open(shelf, GARAGE, &saved, "#{ limit: 1500, is_first: true }");
        run.wait(READY);
        // The first words wait for the player, whom the garage does not follow yet.
        run.press(ScreenButton::Start);
        run.wait(READY);
        assert!(run.request.is_none());
        let request = press_until_request(&mut run, &[ScreenButton::Confirm, ScreenButton::Start]);
        assert!(matches!(request, ScreenRequest::Open { .. }), "{request:?}");
    }
}

#[test]
fn a_reward_without_any_place_is_left_or_waits_for_the_garage() {
    for shelf in shelves() {
        let unit = |number| {
            format!(r#"#{{ number: {number}, borg: "pl0000", colour: "normal", level: 0, experience: 0 }}"#)
        };
        let owned: Vec<String> = (1..=MOST_BORGS).map(unit).collect();
        let (hand, away) = owned.split_at(200);
        let full = format!(
            "#{{ level: 0, owned: [{}], stored: [{}], next_number: {} }}",
            hand.join(","),
            away.join(","),
            MOST_BORGS + 1
        );
        let saved = saved_with(CAMPAIGN, &full);
        let question = "#{ kind: \"borgs\", limit: 1500 }";
        let mut run = open(shelf, FULL_STOCK, &saved, question);
        run.wait(READY);
        run.press(ScreenButton::Confirm);
        run.wait(READY);
        assert!(matches!(run.request, Some(ScreenRequest::Close)));

        let mut run = open(shelf, FULL_STOCK, &saved, question);
        run.wait(READY);
        run.press(ScreenButton::Down);
        run.wait(BEAT);
        run.press(ScreenButton::Confirm);
        run.wait(READY);
        let request = run.request.take();
        assert!(
            matches!(&request, Some(ScreenRequest::Visit { screen, .. }) if screen.as_str() == GARAGE),
            "{request:?}"
        );
        // Nothing has been put away: the question comes back.
        run.wait(READY);
        assert!(run.request.is_none());
        run.press(ScreenButton::Down);
        run.wait(BEAT);
        run.press(ScreenButton::Confirm);
        run.wait(READY);
        assert!(run.request.is_some());
    }
}

#[test]
fn the_records_lead_to_another_screen() {
    for shelf in shelves() {
        let saved = saved_with(CAMPAIGN, FINISHED);
        let mut run = open(shelf, RECORDS, &saved, "#{}");
        let request = press_until_request(&mut run, &[ScreenButton::Confirm]);
        let screens = &shelf.library().screens;
        let is_another = |screen: &DefinitionId| screens.contains_key(screen) && screen.as_str() != RECORDS;
        assert!(
            matches!(&request, ScreenRequest::Open { screen, .. } if is_another(screen)),
            "{request:?}"
        );
    }
}
