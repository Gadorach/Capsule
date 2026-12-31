//! What the player holds as a battle begins after a lesson.

use capsule_rehearsal::game::RehearsedGame as _;
use capsule_rehearsal::game::memory::{part, word};
use capsule_screen::input::ScreenButton;
use capsule_simulation::battle::UnitThreads;

use super::played_session::PlayedSession;
use crate::input::{ControlPorts, ControlState};
use crate::tested_discs::{discs, library};

/// Ticks after which a lesson has no end.
const LONGEST_LESSON: u32 = 6_000;
/// Ticks after which a fight should have begun.
const LONGEST_START: u32 = 1_000;
/// Ticks a button is held once the fight has begun, then those it is let go.
const HELD_TICKS: u32 = 40;
const FREE_TICKS: u32 = 5;
const REQUEST: &str = r#"#{
    mission: "mission_001", level: 0, time: 0, mode: "play", name: "",
    squad: [#{ number: 1, borg: "pl0615", colour: "normal", level: 0 }],
    ally: 0, ally_skill: 0, ally_squad: [],
}"#;

/// Plays a tick with the button that jumps and goes on in the screens, and tells whether the borg of the player goes up.
fn goes_up(game: &mut PlayedSession, is_held: bool) -> bool {
    let mut ports = ControlPorts::default();
    *ports.plug(0).expect("a controller") = ControlState {
        jump: is_held,
        buttons: is_held.then_some(ScreenButton::Confirm).into_iter().collect(),
        ..ControlState::default()
    };
    game.play(&ports).unwrap_or_else(|error| panic!("{error:?}"));
    let player = game.view().and_then(|view| view.player());
    player.is_some_and(|unit| unit.state().vertical_speed > 0.0)
}

/// Whether the player is being told something.
fn is_told(game: &PlayedSession) -> bool {
    part(game.memory(), &["lesson", "stops"])
        .as_bool()
        .unwrap_or_default()
}

#[test]
fn the_button_that_ends_a_lesson_does_nothing_in_the_battle() {
    for disc in discs() {
        let game = library(&disc).and_then(|library| PlayedSession::played(library, UnitThreads::One));
        let mut game = game.unwrap_or_else(|error| panic!("{error:?}"));
        game.open_battle(REQUEST).expect("the battle of a mission");
        let mut was_told = false;
        let ends = (0..LONGEST_LESSON).any(|tick| {
            // The last panel closes while the button that has ended it is still held.
            let is_closing = word(game.memory(), &["lesson", "state"]) == "closing";
            goes_up(&mut game, is_closing || tick % 2 == 0);
            let has_been_told = was_told;
            was_told = is_told(&game);
            has_been_told && !was_told
        });
        assert!(ends);
        // The button is held from the lesson to the beginning of the fight, then a little longer.
        let is_fighting = |game: &PlayedSession| word(game.memory(), &["lead", "state"]) == "playing";
        assert!((0..LONGEST_START).all(|_| is_fighting(&game) || !goes_up(&mut game, true)));
        assert!(is_fighting(&game));
        assert!((0..HELD_TICKS).all(|_| !goes_up(&mut game, true)));
        assert!((0..FREE_TICKS).all(|_| !goes_up(&mut game, false)));
        assert!((0..HELD_TICKS).any(|_| goes_up(&mut game, true)));
    }
}
