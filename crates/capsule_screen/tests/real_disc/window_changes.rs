//! Screens whose window changes of shape while they are shown.

use capsule_screen::input::ScreenButton;
use capsule_screen::player::ScreenOpening;
use capsule_screen::saved::SavedData;
use capsule_screen::shelf::SceneShelf;
use glam::Vec2;
use rhai::Map;

use super::screen_run::{ScreenRun, script_value, shelves};

const CAMPAIGN: &str = "campaign";
/// Ticks before the window changes, and those after which everything is where it goes.
const BEFORE: usize = 90;
const AFTER: usize = 240;
/// Ticks between the two moments that tell what moves by itself.
const MOMENT: usize = 7;
/// What the pictures of a wide and of a high window show, in pictures of the original shape.
const WIDE: Vec2 = Vec2::new(1.8, 1.0);
const HIGH: Vec2 = Vec2::new(1.0, 1.8);
/// Differences that are told for each screen.
const SHOWN_DIFFERENCES: usize = 6;
/// How far a thing can be from its place, in units of the original.
const TOLERANCE: f32 = 0.5;
/// What the player owns.
const OWNED: &str = r#"#{
    owned: [
        #{ number: 1, borg: "pl0000", colour: "normal", level: 0, experience: 0, is_new: false, place: 0 },
        #{ number: 2, borg: "pl0008", colour: "gold", level: 3, experience: 70, is_new: false, place: 1 },
    ],
    stored: [],
    crystals: [],
    next_number: 3,
    forces: [#{ name: "A", units: [1, 2] }],
    force: 0,
    known: #{ owned: #{ "15": ["normal"], "16": ["gold"] }, seen: #{ "15": ["normal"], "16": ["gold"], "19": ["normal"] } },
}"#;

/// A screen, what it is told, and what is pressed before the window changes.
struct Shown {
    screen: &'static str,
    arguments: &'static str,
    presses: &'static [ScreenButton],
}

const CAMPAIGN_MENUS: [Shown; 8] = [
    Shown {
        screen: "title",
        arguments: "#{}",
        presses: &[],
    },
    Shown {
        screen: "title",
        arguments: "#{ selected: 0 }",
        presses: &[ScreenButton::Confirm],
    },
    Shown {
        screen: "save_choice",
        arguments: "#{}",
        presses: &[],
    },
    Shown {
        screen: "story",
        arguments: "#{}",
        presses: &[],
    },
    Shown {
        screen: "campaign",
        arguments: "#{}",
        presses: &[],
    },
    Shown {
        screen: "campaign",
        arguments: "#{}",
        presses: &[ScreenButton::Confirm],
    },
    Shown {
        screen: "campaign_records",
        arguments: "#{}",
        presses: &[],
    },
    Shown {
        screen: "force_choice",
        arguments: r#"#{ mission: "mission_146", energy: 900, back: #{ mode: "back" } }"#,
        presses: &[],
    },
];
const STOCK_MENUS: [Shown; 7] = [
    Shown {
        screen: "garage",
        arguments: "#{}",
        presses: &[],
    },
    Shown {
        screen: "garage",
        arguments: "#{}",
        presses: &[ScreenButton::Next],
    },
    Shown {
        screen: "garage",
        arguments: "#{}",
        presses: &[ScreenButton::Previous],
    },
    Shown {
        screen: "borg_sheet",
        arguments: r#"#{
            thing: #{ number: 1, borg: "pl0000", colour: "normal", level: 0, experience: 0 },
            is_crystal: false,
            is_owner: true,
        }"#,
        presses: &[],
    },
    Shown {
        screen: "collection",
        arguments: "#{}",
        presses: &[],
    },
    Shown {
        screen: "trade",
        arguments: "#{}",
        presses: &[],
    },
    Shown {
        screen: "trade",
        arguments: "#{}",
        presses: &[ScreenButton::Confirm, ScreenButton::Confirm],
    },
];
const BATTLE_MENUS: [Shown; 11] = [
    Shown {
        screen: "challenge",
        arguments: "#{}",
        presses: &[],
    },
    Shown {
        screen: "challenge",
        arguments: "#{}",
        presses: &[ScreenButton::Confirm],
    },
    Shown {
        screen: "challenge",
        arguments: "#{}",
        presses: &[ScreenButton::Confirm, ScreenButton::Start],
    },
    Shown {
        screen: "challenge",
        arguments: "#{}",
        presses: &[ScreenButton::Confirm, ScreenButton::Start, ScreenButton::Start],
    },
    Shown {
        screen: "versus",
        arguments: "#{}",
        presses: &[],
    },
    Shown {
        screen: "versus",
        arguments: "#{}",
        presses: &[ScreenButton::Confirm],
    },
    Shown {
        screen: "versus",
        arguments: "#{}",
        presses: &[ScreenButton::Confirm, ScreenButton::Start],
    },
    Shown {
        screen: "versus",
        arguments: "#{}",
        presses: &[ScreenButton::Confirm, ScreenButton::Start, ScreenButton::Start],
    },
    Shown {
        screen: "versus",
        arguments: "#{}",
        presses: &[
            ScreenButton::Confirm,
            ScreenButton::Start,
            ScreenButton::Start,
            ScreenButton::Start,
        ],
    },
    Shown {
        screen: "versus",
        arguments: "#{}",
        presses: &[
            ScreenButton::Confirm,
            ScreenButton::Start,
            ScreenButton::Start,
            ScreenButton::Start,
            ScreenButton::Start,
        ],
    },
    Shown {
        screen: "versus",
        arguments: "#{}",
        presses: &[
            ScreenButton::Confirm,
            ScreenButton::Start,
            ScreenButton::Start,
            ScreenButton::Start,
            ScreenButton::Start,
            ScreenButton::Start,
        ],
    },
];

/// A campaign that has just begun, whose player owns some borgs.
fn saved(shelf: &SceneShelf) -> SavedData {
    let mut run = ScreenRun::open(shelf, CAMPAIGN, &SavedData::default(), Map::new());
    run.wait(BEFORE);
    let memory: Map = run.memory().clone().cast();
    let mut campaign: Map = memory[CAMPAIGN].clone().cast();
    campaign.extend(script_value(OWNED).cast::<Map>());
    let saved = SavedData::default();
    saved.set(CAMPAIGN.to_owned(), campaign.into());
    saved
}

impl Shown {
    /// Shows the screen in a window whose shape changes once everything is there.
    fn run(&self, shelf: &SceneShelf, saved: &SavedData, from: Vec2, to: Vec2) -> ScreenRun {
        let mut run = ScreenRun::begin(
            shelf,
            ScreenOpening {
                arguments: script_value(self.arguments).cast::<Map>(),
                saved: saved.clone().into(),
                spread: from,
                ..ScreenOpening::new(self.screen.parse().expect("a valid name"), 1)
            },
        );
        run.wait(BEFORE);
        for button in self.presses {
            run.press(*button);
            run.wait(BEFORE);
        }
        run.fit(to);
        run.wait(AFTER);
        run
    }
}

/// What a screen shows, what moves by itself being only counted.
fn seen(run: &mut ScreenRun) -> Vec<(String, Vec<f32>)> {
    let first = run.seen();
    run.wait(MOMENT);
    let mut second = run.seen();
    let mut is_still = |thing: &(String, Vec<f32>)| {
        let same = second.iter().position(|other| other == thing);
        same.map(|position| second.swap_remove(position)).is_some()
    };
    let still: Vec<bool> = first.iter().map(&mut is_still).collect();
    let things = first.into_iter().zip(still);
    things
        .map(|((name, place), is_still)| (name, if is_still { place } else { Vec::new() }))
        .collect()
}

/// What is missing or not at its place in what a screen shows.
fn differences(shown: &[(String, Vec<f32>)], expected: &[(String, Vec<f32>)]) -> Vec<String> {
    let mut left: Vec<_> = shown.iter().collect();
    let mut differences = Vec::new();
    for (name, place) in expected {
        let same = left.iter().position(|(other, seen)| {
            let mut pairs = seen.iter().zip(place);
            other == name && seen.len() == place.len() && pairs.all(|(a, b)| (a - b).abs() < TOLERANCE)
        });
        match same {
            Some(position) => {
                left.remove(position);
            }
            None => differences.push(format!("misses {name} at {place:.1?}")),
        }
    }
    differences.extend(
        left.iter()
            .map(|(name, place)| format!("still has {name} at {place:.1?}")),
    );
    differences
}

/// Shows each screen in a window that changes and in one that has always had its last shape.
fn check(screens: &[Shown]) {
    let mut wrong = Vec::new();
    for shelf in shelves() {
        let saved = saved(shelf);
        for shown in screens {
            for (from, to) in [(WIDE, HIGH), (HIGH, WIDE)] {
                let expected = seen(&mut shown.run(shelf, &saved, to, to));
                let differences = differences(&seen(&mut shown.run(shelf, &saved, from, to)), &expected);
                if !differences.is_empty() {
                    let head = format!("{} after {:?}, from {from} to {to}", shown.screen, shown.presses);
                    let first: Vec<_> = differences.iter().take(SHOWN_DIFFERENCES).cloned().collect();
                    wrong.push(format!(
                        "{head}: {} differences\n  {}",
                        differences.len(),
                        first.join("\n  ")
                    ));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn the_menus_of_the_campaign_follow_their_window() {
    check(&CAMPAIGN_MENUS);
}

#[test]
fn the_menus_of_the_borgs_follow_their_window() {
    check(&STOCK_MENUS);
}

#[test]
fn the_menus_of_the_battles_follow_their_window() {
    check(&BATTLE_MENUS);
}
