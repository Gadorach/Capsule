//! What the editor shows, which leaves the game of the player as it was.

use std::path::Path;

use capsule_rehearsal::game::RehearsedGame as _;
use capsule_screen::board::SoundOrder;
use capsule_screen::input::ScreenButton;
use rhai::INT;

use super::played_session::PlayedSession;
use super::shown_editor::{folder, main_menu, show_screen, wait};
use crate::audio::SoundRequest;
use crate::battle::BattleSetup;
use crate::editor::NextScreen;
use crate::settings::UserFolder;
use crate::tested_discs::{discs, library};

const TITLE: &str = "title";
const EXCHANGE: &str = "trade";
const RECORDS: &str = "campaign_records";
/// The part of what a player keeps that the campaign has.
const CAMPAIGN: &str = "campaign";
/// A part of what a player keeps, which no screen knows.
const MARK: &str = "mark";

/// What the editor asks for a screen that needs nothing.
fn next(screen: &str) -> NextScreen {
    NextScreen {
        screen: screen.parse().expect("a name"),
        arguments: Default::default(),
        ahead: None,
    }
}

/// Everything the player keeps, as it is written.
fn kept(game: &PlayedSession) -> String {
    serde_json::to_string(&game.saves().chosen()).expect("what a file can have")
}

/// Has the game write its saves in a folder.
fn write_saves(game: &mut PlayedSession, folder: &Path) {
    let user = UserFolder::new(Some(folder.to_owned())).expect("a folder");
    game.session_mut().save_files = Some(user.saves());
}

/// How many musics start in what is to be heard since the last call.
fn started_musics(game: &mut PlayedSession) -> usize {
    let sounds = game.session_mut().take_sounds().into_iter();
    let musics = sounds.filter(|sound| matches!(sound, SoundRequest::Order(SoundOrder::Music(_))));
    musics.count()
}

#[test]
fn what_is_shown_leaves_the_saves_and_the_screen_of_the_player() {
    for (number, disc) in discs().into_iter().enumerate() {
        let folder = folder("shown_screen", number);
        let mut game = main_menu(library(&disc).expect("the content"));
        write_saves(&mut game, &folder);
        game.saves().chosen().set(MARK.to_owned(), INT::from(3).into());
        let before = kept(&game);

        // The exchange gives a campaign to who comes without any.
        show_screen(&mut game, &next(EXCHANGE));
        game.advance(&[ScreenButton::Confirm])
            .expect("somebody who comes");
        wait(&mut game);
        let session = game.session_mut();
        assert!(session.aside.is_some());
        let copy = session.saved.player.chosen();
        assert!(copy.get(CAMPAIGN).is_some() && copy.get(MARK).is_some());
        // The records have none to tell.
        show_screen(&mut game, &next(RECORDS));
        assert_eq!(game.screen(), RECORDS);
        assert_eq!(kept(&game), before);
        assert!(!folder.exists());

        assert!(game.session_mut().go_back());
        assert_eq!(game.screen(), TITLE);
        assert_eq!(started_musics(&mut game), 1);
        assert!(!game.session_mut().go_back());
        wait(&mut game);
        assert_eq!(kept(&game), before);
    }
}

#[test]
fn a_battle_goes_on_with_its_music_once_nothing_is_shown() {
    for disc in discs() {
        let library = library(&disc).expect("the content");
        let battle = BattleSetup::first(&library).expect("a battle");
        let mut game = PlayedSession::chosen(library, battle).expect("a game");
        wait(&mut game);
        let before = game.told_battle();
        show_screen(&mut game, &next("collection"));
        assert!(game.view().is_none());
        assert!(game.session_mut().go_back());
        assert_eq!(started_musics(&mut game), 1);
        assert!(game.is_chosen());
        assert_eq!(game.told_battle(), before);
    }
}
