//! The menus where a player chooses a mode of the story or of the challenge.

use std::collections::BTreeMap;

use capsule_content::modification::ContentChoices;
use capsule_screen::input::ScreenButton;
use capsule_screen::player::ScreenRequest;
use capsule_screen::saved::SavedData;
use rhai::Map;

use super::screen_run::{ScreenRun, script_value, shelves_read_in, shelves_with};

const MOD: &str = "modes";
const MENUS: [&str; 2] = ["mode_choice", "mode_stories"];
/// Languages of the mod whose words are the longest.
const LANGUAGES: [&str; 2] = ["fr", "de"];
/// Ticks a menu takes to let the player act, and those between two choices.
const READY: usize = 80;
const BEAT: usize = 10;
/// Choices of the longest menu.
const CHOICES: usize = 6;
/// Where the bubble ends, with what a sum of lengths may add to it.
const BUBBLE_END: f32 = 512.01;

/// Ticks that a screen takes to leave its place to the next one.
const LEAVING: usize = 120;

fn choices() -> ContentChoices {
    ContentChoices {
        modifications: BTreeMap::from([(MOD.parse().expect("a valid name"), true)]),
        ..ContentChoices::default()
    }
}

#[test]
fn a_run_waits_while_a_borg_of_it_is_not_there() {
    for shelf in shelves_with("mods", &choices()) {
        for (borg, expected) in [("pl0615", "mode_camp"), ("of_a_mod", "mode_players")] {
            let kept = format!(
                r#"#{{ records: #{{}}, runs: #{{ mode_roguelike: #{{
                    mode: "mode_roguelike", round: 2, stage: (), ticks: 0, offers: [],
                    players: [#{{
                        port: 0, name: "ONE", lost: [], points: 0, defeated: [],
                        squad: [#{{ borg: "{borg}", colour: "normal", level: 0 }}],
                    }}],
                }} }} }}"#
            );
            let saved = SavedData::default();
            saved.set("modes".to_owned(), script_value(&kept));
            let mut run = ScreenRun::open(&shelf, "mode_choice", &saved, Map::new());
            run.wait(READY);
            // The first mode is the challenge of the game.
            run.press(ScreenButton::Down);
            run.press(ScreenButton::Confirm);
            run.wait(LEAVING);
            let Some(ScreenRequest::Open { screen, .. }) = run.request else {
                panic!("the menu stays");
            };
            assert_eq!(screen.as_str(), expected);
        }
    }
}

#[test]
fn what_is_told_of_a_mode_stays_in_its_bubble() {
    let choices = choices();
    for language in LANGUAGES {
        for shelf in shelves_read_in(language, "mods", &choices) {
            for menu in MENUS {
                let mut run = ScreenRun::open(&shelf, menu, &SavedData::default(), Map::new());
                run.wait(READY);
                for choice in 0..CHOICES {
                    let end = run.end_of_texts();
                    assert!(end > 0.0, "nothing is told in {menu}");
                    assert!(end <= BUBBLE_END, "{menu}, {choice}, {language}: {end}");
                    run.press(ScreenButton::Down);
                    run.wait(BEAT);
                }
            }
        }
    }
}
