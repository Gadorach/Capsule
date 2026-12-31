//! Where the player goes back to once the content has been read again.

use capsule_rehearsal::game::RehearsedGame as _;
use capsule_screen::input::ScreenButton;

use super::played_session::PlayedSession;
use crate::activity::FirstActivity;
use crate::tested_discs::discs;

/// Most ticks before the screen that is waited for comes.
const PATIENCE: usize = 1_000;
/// Ticks a screen is left alone before a button is pressed.
const REST: usize = 90;

/// Goes on until a screen comes, a button being pressed from time to time.
fn arrive_at(game: &mut PlayedSession, screen: &str, button: Option<ScreenButton>) {
    let has_come = (1..PATIENCE).any(|tick| {
        let pressed = button.filter(|_| tick.is_multiple_of(REST));
        game.advance(pressed.as_slice()).expect("a game that goes on");
        game.screen() == screen
    });
    assert!(has_come, "{screen} never comes");
}

/// The screen where the player goes back to, if there is one.
fn place(game: &mut PlayedSession) -> Option<String> {
    match game.session_mut().place()? {
        FirstActivity::Screen { screen, .. } => Some(screen.into()),
        FirstActivity::Battle { .. } | FirstActivity::Past(_) => None,
    }
}

#[test]
fn the_player_goes_back_to_a_screen_that_does_not_tell_the_end_of_a_battle() {
    for disc in discs() {
        let mut game = PlayedSession::new(&disc, "garage", 1).expect("a game");
        assert_eq!(place(&mut game).as_deref(), Some("garage"));

        game.open_with("demonstration_opening", "#{}").expect("a screen");
        arrive_at(&mut game, "demonstration", None);
        assert_eq!(place(&mut game), None, "a battle does not start again");
        arrive_at(&mut game, "title", Some(ScreenButton::Start));
        assert_eq!(place(&mut game), None, "what follows a battle does not either");
        game.open_with("collection", "#{}").expect("a screen");
        arrive_at(&mut game, "collection", None);
        assert_eq!(place(&mut game).as_deref(), Some("collection"));
    }
}
