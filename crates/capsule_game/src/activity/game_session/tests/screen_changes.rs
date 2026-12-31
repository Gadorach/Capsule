//! What is seen when a screen comes after another one.

use std::path::Path;

use capsule_rehearsal::campaign::{CampaignPlan, CampaignPlayer, LossPlan};
use capsule_rehearsal::game::RehearsedGame as _;
use capsule_screen::input::ScreenButton;
use rhai::Map;

use super::played_session::PlayedSession;
use super::watched_game::WatchedGame;
use crate::tested_discs::discs;

/// Ticks a screen is looked at once it has come.
const AROUND: usize = 40;
/// Most ticks before the screen that is waited for comes.
const PATIENCE: usize = 1_000;
/// Longer than a demonstration lasts.
const DEMONSTRATION: usize = 4_000;
/// Ticks of its last fade during which it is not looked at yet, since its camera leaves at once a borg that something
/// hides.
const DEMONSTRATION_FADE: usize = 50;
/// Ticks a screen is left alone before a button is pressed.
const REST: usize = 90;
/// Battles of the campaign the player goes through, and the ticks after which each is cut short.
const BATTLES: u32 = 2;
const CUT_BATTLE: u32 = 60;
/// Screens that need nothing to be opened, with what they are told.
const SCREENS: [(&str, &str); 12] = [
    ("title", "#{}"),
    ("opening", "#{}"),
    ("opening", "#{ skips_logos: true }"),
    ("demonstration_opening", "#{}"),
    ("story", "#{}"),
    ("prologue", "#{}"),
    ("campaign", "#{}"),
    ("garage", "#{}"),
    ("collection", "#{}"),
    ("trade", "#{}"),
    ("challenge", "#{}"),
    ("versus", "#{}"),
];

/// A game that starts on a screen and is looked at.
fn watched(disc: &Path, screen: &str) -> WatchedGame {
    WatchedGame::new(PlayedSession::new(disc, screen, 1).expect("a game"))
}

/// Goes on until a screen comes, then for a while.
fn arrive_at(game: &mut WatchedGame, screen: &str) {
    arrive_with(game, screen, |_| None);
}

/// Goes on until a screen comes, with the button of each tick, then for a while.
fn arrive_with(game: &mut WatchedGame, screen: &str, button: impl Fn(usize) -> Option<ScreenButton>) {
    let has_come = (0..PATIENCE).any(|tick| {
        game.advance(button(tick).as_slice())
            .expect("a game that goes on");
        game.screen() == screen
    });
    assert!(has_come, "{screen} never comes");
    game.wait(AROUND);
}

/// Whether the script of a screen remembers that something is true.
fn has_memory(game: &WatchedGame, name: &str) -> bool {
    let memory = game.memory().read_lock::<Map>();
    memory.is_some_and(|memory| memory.get(name).and_then(|value| value.as_bool().ok()) == Some(true))
}

/// Fails when a game has flashed.
fn expect_no_flash(mut game: WatchedGame) {
    game.check();
    let flashes = game.flashes();
    assert!(flashes.borrow().is_empty(), "{:#?}", flashes.borrow());
}

#[test]
fn every_screen_comes_without_a_flash() {
    for disc in discs() {
        let mut game = watched(&disc, "title");
        for (screen, arguments) in SCREENS {
            game.game.open_with(screen, arguments).expect("a screen");
            game.watch();
            game.wait(2 * AROUND);
            game.check();
        }
        expect_no_flash(game);
    }
}

#[test]
fn the_demonstration_gives_way_without_a_flash() {
    for disc in discs() {
        let mut game = watched(&disc, "demonstration_opening");
        arrive_at(&mut game, "demonstration");
        game.check();
        let is_leaving = (0..DEMONSTRATION).any(|_| {
            game.game.advance(&[]).expect("a battle that goes on");
            has_memory(&game, "is_leaving")
        });
        assert!(is_leaving, "the demonstration never ends");
        for _ in 0..DEMONSTRATION_FADE {
            game.game.advance(&[]).expect("a battle that goes on");
        }
        arrive_at(&mut game, "opening");
        expect_no_flash(game);
    }
}

#[test]
fn the_sheet_of_a_borg_comes_and_goes_without_a_flash() {
    for disc in discs() {
        let mut game = watched(&disc, "garage");
        game.wait(REST);
        game.advance(&[ScreenButton::Extra])
            .expect("a garage that goes on");
        arrive_at(&mut game, "borg_sheet");
        game.advance(&[ScreenButton::Cancel])
            .expect("a sheet that goes on");
        arrive_at(&mut game, "garage");
        expect_no_flash(game);
    }
}

#[test]
fn a_new_player_comes_to_the_story_without_a_flash() {
    for disc in discs() {
        let mut game = watched(&disc, "title");
        let confirms = |tick: usize| tick.is_multiple_of(REST).then_some(ScreenButton::Confirm);
        arrive_with(&mut game, "story", confirms);
        expect_no_flash(game);
    }
}

#[test]
fn the_campaign_goes_from_a_battle_to_another_without_a_flash() {
    for disc in discs() {
        let game = watched(&disc, "title");
        let flashes = game.flashes();
        let plan = CampaignPlan {
            campaigns: 1,
            battle_ticks: CUT_BATTLE,
            patience: u32::MAX,
            losses: LossPlan::First(0),
            seed: 1,
        };
        let mut player = CampaignPlayer::new(game, plan);
        player.play_battles(BATTLES).expect("battles that end");
        assert!(flashes.borrow().is_empty(), "{:#?}", flashes.borrow());
    }
}
