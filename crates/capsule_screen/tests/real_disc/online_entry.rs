//! The globe of the main menu, which leads to the online games.

use capsule_content::modification::ContentChoices;
use capsule_screen::input::ScreenButton;
use capsule_screen::player::ScreenRequest;
use capsule_screen::saved::SavedData;
use rhai::Map;

use super::screen_run::{ScreenRun, shelves_read_in};

const TITLE: &str = "title";
/// The choice of the globe, and the screen it leads to.
const ENTRY: &str = "online";
/// Languages that do not write it the same way.
const LANGUAGES: [&str; 2] = ["en", "fr"];
/// Ticks the menu takes to let the player act, and those between two choices.
const READY: usize = 120;
const BEAT: usize = 5;
/// The ways from the first gear of the menu, and what they lead to.
const WAYS: [(&[ScreenButton], &str); 6] = [
    (&[ScreenButton::Left], "versus"),
    (&TO_ENTRY, ENTRY),
    (
        &[ScreenButton::Left, ScreenButton::Left, ScreenButton::Left],
        ENTRY,
    ),
    (
        &[ScreenButton::Left, ScreenButton::Left, ScreenButton::Right],
        "versus",
    ),
    (
        &[ScreenButton::Left, ScreenButton::Left, ScreenButton::Up],
        "collection",
    ),
    (
        &[
            ScreenButton::Left,
            ScreenButton::Left,
            ScreenButton::Up,
            ScreenButton::Down,
        ],
        ENTRY,
    ),
];
/// The shortest way to the globe, which is after the versus.
const TO_ENTRY: [ScreenButton; 2] = [ScreenButton::Left; 2];

/// The screen that a menu opens once some buttons were pressed.
fn led_to(mut run: ScreenRun, ways: &[ScreenButton]) -> String {
    run.wait(READY);
    for button in ways {
        run.press(*button);
        run.wait(BEAT);
    }
    run.press(ScreenButton::Confirm);
    run.wait(READY);
    let Some(ScreenRequest::Open { screen, .. }) = run.request else {
        panic!("the menu does not lead anywhere after {ways:?}");
    };
    screen.as_str().to_owned()
}

#[test]
fn the_globe_is_reached_from_the_gears_around_it_and_left_for_them() {
    for language in LANGUAGES {
        for shelf in shelves_read_in(language, "none", &ContentChoices::default()) {
            let open = |arguments| ScreenRun::open(&shelf, TITLE, &SavedData::default(), arguments);
            for (ways, screen) in WAYS {
                assert_eq!(led_to(open(Map::new()), ways), screen, "{ways:?}");
            }
            // The menu goes back to the globe after the online games.
            let back = Map::from_iter([("selected".into(), ENTRY.into())]);
            assert_eq!(led_to(open(back), &[]), ENTRY);
        }
    }
}
