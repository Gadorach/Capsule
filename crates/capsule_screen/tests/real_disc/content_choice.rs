//! The mods and the additions of the game, turned on and off from the options of the title.

use std::collections::BTreeMap;
use std::sync::Arc;

use capsule_content::definition::common::DefinitionId;
use capsule_content::library::ContentLibrary;
use capsule_content::modification::ContentChoices;
use capsule_screen::input::ScreenButton;
use capsule_screen::player::ScreenRequest;
use capsule_screen::saved::SavedData;
use capsule_screen::shelf::SceneShelf;
use rhai::Map;

use super::screen_run::{ScreenRun, libraries_with, script_value};

const TITLE: &str = "title";
/// Mods made for these tests: the second one needs the first one, and the third one, off, refuses the second one.
const MODS: &str = "crates/capsule_screen/tests/real_disc/mods";
/// Ticks the title takes to go to its menu, and from there to the options.
const READY: usize = 120;
/// Ticks a page of the options takes to come.
const TURN: usize = 10;

fn libraries(choices: &ContentChoices) -> Vec<ContentLibrary> {
    libraries_with(MODS, choices)
}

/// The mods of the options.
fn show(library: ContentLibrary) -> ScreenRun {
    let shelf = SceneShelf::new(Arc::new(library));
    let options: Map = script_value("#{ selected: 5 }").cast();
    let mut run = ScreenRun::open(&shelf, TITLE, &SavedData::default(), options);
    run.wait(READY);
    run.press(ScreenButton::Confirm);
    run.wait(READY);
    // The mods come after the sounds when nothing is known of the computer.
    run.press(ScreenButton::Next);
    run.wait(TURN);
    run
}

/// Goes to a line of the mods, then gives it the choice that a button leads to.
fn turn(run: &mut ScreenRun, id: &str, button: ScreenButton) {
    let lines = run
        .held(&["board", "mods", "lines"])
        .into_array()
        .expect("a list");
    let mut ids = lines.into_iter().map(|line| line.cast::<Map>()["id"].clone());
    let place = ids.position(|other| other.into_string().is_ok_and(|other| other == id));
    let place = place.unwrap_or_else(|| panic!("`{id}` is not there"));
    let chosen = run.held(&["board", "line"]).as_int().expect("a position");
    let chosen = usize::try_from(chosen).expect("a position");
    let way = if place < chosen {
        ScreenButton::Up
    } else {
        ScreenButton::Down
    };
    for _ in 0..place.abs_diff(chosen) {
        run.press(way);
    }
    run.press(button);
}

/// The title once some mods were turned on or off, which the options have gone back to.
fn choose(library: ContentLibrary, turns: &[(&str, ScreenButton)]) -> ScreenRun {
    let mut run = show(library);
    for (id, button) in turns {
        turn(&mut run, id, *button);
    }
    run.press(ScreenButton::Cancel);
    run.wait(READY);
    run
}

/// The addition of the first mod.
fn bridge() -> DefinitionId {
    "bridge".parse().expect("a valid name")
}

fn states(choices: &BTreeMap<DefinitionId, bool>) -> Vec<(&str, bool)> {
    choices.iter().map(|(id, is_on)| (id.as_str(), *is_on)).collect()
}

#[test]
fn a_mod_goes_with_those_it_needs_and_without_those_it_refuses() {
    for library in libraries(&ContentChoices::default()) {
        // The third mod is turned on, then the first one is turned off.
        let turns = [("third", ScreenButton::Right), ("first", ScreenButton::Left)];
        let run = choose(library, &turns);
        let Some(ScreenRequest::Reload { choices, screen, .. }) = run.request else {
            panic!("the content stays the same");
        };
        assert_eq!(screen.as_str(), TITLE);
        // The modes of the game are chosen in the same place.
        let expected = [
            ("campaign_coop", false),
            ("first", false),
            ("giant_battle", false),
            ("modes", false),
            ("second", false),
            ("third", true),
        ];
        assert_eq!(states(&choices.modifications), expected);
        assert!(choices.additions[&bridge()]);
        for library in libraries(&choices) {
            let loaded = library.modifications.loaded.iter();
            let names: Vec<_> = loaded.map(|one| one.manifest.id.as_str()).collect();
            assert_eq!(names, ["online", "third"]);
            assert!(!library.additions.contains_key(&bridge()));
        }
    }
}

#[test]
fn an_addition_is_turned_off() {
    for library in libraries(&ContentChoices::default()) {
        let run = choose(library, &[(bridge().as_str(), ScreenButton::Left)]);
        let Some(ScreenRequest::Reload { choices, .. }) = run.request else {
            panic!("the content stays the same");
        };
        assert!(!choices.additions[&bridge()]);
        for library in libraries(&choices) {
            assert!(!library.additions[&bridge()].is_on);
        }
    }
}

#[test]
fn nothing_is_loaded_again_without_any_change() {
    for library in libraries(&ContentChoices::default()) {
        let turns = [("second", ScreenButton::Left), ("second", ScreenButton::Right)];
        assert!(choose(library, &turns).request.is_none());
    }
}
