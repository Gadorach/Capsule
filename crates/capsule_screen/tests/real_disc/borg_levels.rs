//! What the screens tell of the borgs whose level no battle gives.

use std::sync::Arc;

use capsule_content::definition::ScreenDefinition;
use capsule_content::definition::common::DefinitionId;
use capsule_screen::input::ScreenButton;
use capsule_screen::player::ScreenRequest;
use capsule_screen::saved::SavedData;
use capsule_screen::shelf::SceneShelf;
use glam::Vec2;
use rhai::Map;

use super::garage::{Garage, READY};
use super::screen_run::{ScreenRun, libraries, shelves};

/// The screen the functions come from.
const CAMPAIGN: &str = "campaign";
/// Ticks the hand takes from a cell of the box to the next one.
const CELL_TICKS: usize = 6;
/// Orders of the list.
const SORTS: usize = 6;
/// The script of a screen that only counts, and stops when a count is not the one of the disc.
const COUNTS: &str = r#"
    fn check(told, expected) {
        if told != expected { throw `${told} is not ${expected}`; }
    }

    fn ninja(level, experience) {
        #{ number: 1, borg: "pl0000", colour: "normal", level: level, experience: experience }
    }

    fn start(screen) {
        check([-128, -127, 0, 9, 10].map(|level| borg_health(screen, ninja(level, 0))), [17530, 0, 150, 195, 200]);
        let campaign = #{ owned: [] };
        let cases = [[0, 0, 0], [0, 10, 1], [0, 1000, 9], [9, 1000, 9], [10, 1000, 10], [-128, 255, -128], [-128, 300, -110]];
        for row in cases {
            campaign.owned = [ninja(row[0], 0)];
            campaign.campaign_teach(screen, 1, row[1]);
            check(campaign.owned[0].level, row[2]);
        }
    }

    fn update(screen) {}
"#;

fn name(text: &str) -> DefinitionId {
    text.parse().expect("a valid name")
}

#[test]
fn a_level_no_battle_gives_has_what_is_there_on_the_disc() {
    for mut library in libraries() {
        let screen = ScreenDefinition {
            script: COUNTS.to_owned(),
            ..library.screens[&name(CAMPAIGN)].clone()
        };
        library.screens.insert(name("counts"), screen);
        let shelf = SceneShelf::new(Arc::new(library));
        ScreenRun::open(&shelf, "counts", &SavedData::default(), Map::new()).wait(1);
    }
}

#[test]
fn the_garage_and_the_sheets_show_the_borgs_at_these_levels() {
    const LEVELS: [i32; 5] = [-128, -11, -1, 12, 127];
    let borg = |(number, level): (i32, i32)| {
        format!(
            r#"#{{ number: {number}, borg: "pl0000", colour: "normal", level: {level}, experience: 0, is_new: false }}"#
        )
    };
    let owned: Vec<_> = (1..).zip(LEVELS).map(borg).collect();
    let kept = format!(
        "#{{ owned: [{}], stored: [], crystals: [], next_number: 6 }}",
        owned.join(", ")
    );
    for shelf in shelves() {
        let mut garage = Garage::open(shelf, &kept, Map::new());
        for _ in LEVELS {
            garage.press(ScreenButton::Extra);
            let Some(ScreenRequest::Visit { screen, arguments }) = garage.run.request.take() else {
                panic!("the garage visits no sheet");
            };
            let mut sheet = ScreenRun::open(shelf, screen.as_str(), &garage.run.saved, arguments);
            sheet.wait(READY);
            garage.run.hold(CELL_TICKS, &[], Vec2::X);
            garage.run.wait(READY);
        }
        // The list tells the levels, in the order of each thing it can be sorted by, the level being the first one.
        garage.press(ScreenButton::Other);
        garage.choose(0);
        for sort in 0..SORTS {
            garage.press(ScreenButton::Other);
            garage.choose(sort);
        }
    }
}
