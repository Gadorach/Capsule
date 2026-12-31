//! The mod that makes the pictures of the disc finer.

use std::collections::BTreeMap;

use capsule_content::modification::ContentChoices;
use capsule_simulation::battle::UnitThreads;

use super::played_session::PlayedSession;
use super::shown_editor::wait;
use crate::tested_discs::{discs, library_with};

const MOD: &str = "high_definition";
/// Large enough for the pixels of the textures to be seen.
const PICTURE_SIZE: [u32; 2] = [1280, 960];
/// How far a channel of a pixel is from what it was when it is seen to have changed.
const SEEN_CHANGE: u8 = 16;

#[test]
fn the_finer_pictures_have_the_colours_of_the_disc() {
    for disc in discs() {
        let choices = ContentChoices {
            modifications: BTreeMap::from([(MOD.parse().expect("a valid name"), true)]),
            ..ContentChoices::default()
        };
        let library = library_with(&disc, "mods", choices);
        let game = library.and_then(|library| PlayedSession::played(library, UnitThreads::One));
        let mut game = game.unwrap_or_else(|error| panic!("{error:?}"));
        wait(&mut game);
        let before = game.draw_in(PICTURE_SIZE, 1.0);
        game.session_mut().finish_pictures();
        let after = game.draw_in(PICTURE_SIZE, 1.0);
        let gap = (game.brightness(&after) - game.brightness(&before)).abs();
        assert!(gap < 0.005, "{gap}");
        let [before, after] = [before, after].map(|picture| game.pixels(&picture));
        let changed = before.iter().zip(&after);
        let changed = changed.filter(|(before, after)| before.abs_diff(**after) > SEEN_CHANGE);
        assert!(changed.count() > 1_000);
    }
}
