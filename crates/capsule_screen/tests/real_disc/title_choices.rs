//! From the title to its screens, and back.

use capsule_content::definition::audio::SoundName;
use capsule_screen::board::SoundOrder;
use capsule_screen::input::ScreenButton;
use capsule_screen::player::ScreenRequest;
use capsule_screen::saved::SavedData;
use capsule_screen::shelf::SceneShelf;
use rhai::Map;

use super::screen_run::{ScreenRun, shelves};

const TITLE: &str = "title";
/// Ticks a screen takes to open, and to go away.
const READY: usize = 120;
/// Ticks between the menu and the options.
const OPTIONS: usize = 60;
/// Ticks a page of the options takes to come.
const TURN: usize = 10;
/// Ticks longer than the title waits for a player.
const PATIENCE: usize = 2000;
/// Ticks longer than all the names take.
const CREDITS: usize = 6000;
const TITLE_MUSIC: i64 = 29;
const CREDITS_MUSIC: i64 = 24;
/// The file of the logo of the game, and its gear.
const LOGO: &str = "capsule_logo.glb";
const LOGO_GEAR: usize = 1;

struct Visit {
    screen: String,
    arguments: Map,
}

/// The screen that the title opens after each direction was pressed once.
fn choose(shelf: &SceneShelf, arguments: Map, directions: &[ScreenButton]) -> Visit {
    let mut run = ScreenRun::open(shelf, TITLE, &SavedData::default(), arguments);
    run.wait(READY);
    for direction in directions {
        run.press(*direction);
    }
    leave(run, ScreenButton::Confirm)
}

/// The screen that opens once a button was pressed.
fn leave(mut run: ScreenRun, button: ScreenButton) -> Visit {
    run.press(button);
    run.wait(READY);
    let Some(ScreenRequest::Open { screen, arguments }) = run.request else {
        panic!("the screen stays");
    };
    Visit {
        screen: screen.as_str().to_owned(),
        arguments,
    }
}

/// Goes from the title to a screen and back, then checks that the title still selects it.
fn come_and_go(screen: &str, directions: &[ScreenButton], leaving: ScreenButton) {
    for shelf in shelves() {
        let there = choose(shelf, Map::new(), directions);
        assert_eq!(there.screen, screen);
        let mut run = ScreenRun::open(shelf, screen, &SavedData::default(), there.arguments);
        run.wait(READY);
        let back = leave(run, leaving);
        assert_eq!(back.screen, TITLE);
        assert_eq!(choose(shelf, back.arguments, &[]).screen, screen);
    }
}

#[test]
fn the_title_has_the_same_layers_wherever_it_comes_from() {
    for shelf in shelves() {
        let seen = |arguments: Map| {
            let mut run = ScreenRun::open(shelf, TITLE, &SavedData::default(), arguments);
            run.wait(READY);
            let names = run.seen().into_iter().map(|(name, _)| name);
            names.collect::<Vec<_>>()
        };
        let follows_opening = Map::from_iter([("follows_opening".into(), true.into())]);
        assert_eq!(seen(Map::new()), seen(follows_opening));
    }
}

#[test]
fn the_gears_of_the_logo_go_on_turning_after_the_opening() {
    for shelf in shelves() {
        let turns = |logo_ticks: i64, ticks: usize| {
            let arguments = Map::from_iter([
                ("follows_opening".into(), true.into()),
                ("logo_ticks".into(), logo_ticks.into()),
            ]);
            let mut run = ScreenRun::open(shelf, TITLE, &SavedData::default(), arguments);
            run.wait(ticks);
            run.spin_of(LOGO, LOGO_GEAR).expect("the logo is shown").y
        };
        assert_eq!(turns(0, 4), 3.0);
        assert_eq!(turns(3, 1), 3.0);
    }
}

#[test]
fn the_title_selects_the_garage_again() {
    come_and_go("garage", &[ScreenButton::Right], ScreenButton::Start);
}

#[test]
fn the_title_selects_the_challenge_again() {
    come_and_go("challenge", &[ScreenButton::Up], ScreenButton::Cancel);
}

#[test]
fn the_title_selects_the_versus_again() {
    come_and_go("versus", &[ScreenButton::Left], ScreenButton::Cancel);
}

#[test]
fn the_title_selects_the_trade_again() {
    come_and_go(
        "trade",
        &[ScreenButton::Left, ScreenButton::Up],
        ScreenButton::Cancel,
    );
}

#[test]
fn the_title_selects_the_collection_again() {
    come_and_go(
        "collection",
        &[ScreenButton::Left, ScreenButton::Left, ScreenButton::Up],
        ScreenButton::Cancel,
    );
}

/// Opens the options, then the names of those who made the game.
fn read_credits(shelf: &SceneShelf) -> ScreenRun {
    let mut run = ScreenRun::open(shelf, TITLE, &SavedData::default(), Map::new());
    run.wait(READY);
    for button in [ScreenButton::Right, ScreenButton::Up] {
        run.press(button);
    }
    run.press(ScreenButton::Confirm);
    run.wait(OPTIONS);
    // The credits are the last line of the last page.
    run.press(ScreenButton::Previous);
    run.wait(TURN);
    run.press(ScreenButton::Up);
    run.take_sounds();
    run.press(ScreenButton::Confirm);
    run.wait(READY);
    assert_eq!(musics(&run), [CREDITS_MUSIC]);
    run
}

/// The musics that were asked for since the last time.
fn musics(run: &ScreenRun) -> Vec<i64> {
    let sounds = run.take_sounds().into_iter();
    sounds
        .filter_map(|order| match order {
            SoundOrder::Music(SoundName::Number(number)) => Some(number),
            _ => None,
        })
        .collect()
}

#[test]
fn the_credits_end_by_themselves_or_when_a_player_asks() {
    for shelf in shelves() {
        let mut run = read_credits(shelf);
        run.press(ScreenButton::Cancel);
        run.wait(READY);
        assert_eq!(musics(&run), [TITLE_MUSIC]);

        let mut run = read_credits(shelf);
        run.wait(CREDITS);
        assert_eq!(musics(&run), [TITLE_MUSIC]);
        // The options are there again.
        run.press(ScreenButton::Confirm);
        run.wait(READY);
        assert_eq!(musics(&run), [CREDITS_MUSIC]);
    }
}

#[test]
fn the_machines_fight_when_nobody_plays() {
    for shelf in shelves() {
        let mut run = ScreenRun::open(shelf, TITLE, &SavedData::default(), Map::new());
        run.wait(PATIENCE);
        let Some(ScreenRequest::Open { screen, arguments }) = run.request else {
            panic!("the title waits for ever");
        };
        assert_eq!(screen.as_str(), "demonstration_opening");
        let mut run = ScreenRun::open(shelf, screen.as_str(), &SavedData::default(), arguments);
        // Those who fight are shown as long whatever the players press.
        run.press(ScreenButton::Confirm);
        run.wait(READY);
        assert!(run.request.is_none());
        run.wait(READY);
        let Some(ScreenRequest::Fight { plan, screen, .. }) = run.request else {
            panic!("the machines are shown for ever");
        };
        assert_eq!(screen.as_str(), "demonstration");
        let library = shelf.library();
        assert!(library.stages.contains_key(&plan.stage));
        assert_eq!(plan.teams.len(), 2);
        for team in &plan.teams {
            assert_eq!(team.commanders.len(), 2);
            for commander in &team.commanders {
                assert!(!commander.is_player);
                assert_eq!(commander.squad.len(), 8);
                let borgs = commander.squad.iter().map(|member| &library.borgs[&member.borg]);
                assert!(borgs.into_iter().all(|borg| borg.form_of.is_none()));
            }
        }
    }
}
