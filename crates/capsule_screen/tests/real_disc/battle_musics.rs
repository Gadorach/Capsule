//! The music of the battles that have none of their own.

use std::collections::BTreeSet;
use std::sync::Arc;

use capsule_content::definition::ScreenDefinition;
use capsule_content::definition::audio::SoundName;
use capsule_content::definition::common::DefinitionId;
use capsule_screen::board::SoundOrder;
use capsule_screen::saved::SavedData;
use capsule_screen::shelf::SceneShelf;
use rhai::Map;

use super::screen_run::{ScreenRun, libraries};

/// Times each battle starts.
const DRAWS: usize = 200;
/// The script of a screen that asks for a music at each tick, for a kind of battle after the other.
const JUKEBOX: &str = "
    fn start(screen) { this.tick = 0; }

    fn update(screen) {
        let turn = this.tick % 4;
        this.tick += 1;
        screen.music(
            if turn == 0 { versus_music(screen) } else { challenge_music(screen, [4, 10, 15][turn - 1], turn == 3) }
        );
    }
";
/// The script of a screen that replaces the music at each tick, letting the current one fade.
const FADER: &str = "
    fn start(screen) {}

    fn update(screen) { screen.music(drawn_music(screen, \"final_music\"), 32); }
";

/// A name of the library.
fn name(text: &str) -> DefinitionId {
    text.parse().expect("a valid name")
}

/// A screen without any picture, that only runs a script.
fn jukebox(script: &str) -> ScreenDefinition {
    ScreenDefinition {
        uses: vec![name("battle_musics")],
        script: script.to_owned(),
        ..ScreenDefinition::default()
    }
}

/// The musics of a kind of battle, in order.
fn musics(orders: &[SoundOrder], turn: usize) -> Vec<i64> {
    let numbers = orders.iter().skip(turn).step_by(4).map(|order| match order {
        SoundOrder::Music(SoundName::Number(number)) => *number,
        other => panic!("{other:?} is not a music"),
    });
    numbers.collect::<BTreeSet<_>>().into_iter().collect()
}

#[test]
fn luck_chooses_among_the_musics_of_each_kind_of_battle() {
    for mut library in libraries() {
        library.screens.insert(name("jukebox"), jukebox(JUKEBOX));
        let last = library.free_tables[&name("final_music")].rows[0]["music"].as_integer();
        let last = last.expect("a number");
        let shelf = SceneShelf::new(Arc::new(library));
        let mut run = ScreenRun::open(&shelf, "jukebox", &SavedData::default(), Map::new());
        run.wait(DRAWS * 4);
        let orders = run.take_sounds();
        assert_eq!(orders.len(), DRAWS * 4);
        assert_eq!(musics(&orders, 0), [6, 7, 9, 10, 11, 12, 13, 14, last]);
        assert_eq!(musics(&orders, 1), [6, 7, 9, 10, 11, 12]);
        assert_eq!(musics(&orders, 2), [13, 14]);
        assert_eq!(musics(&orders, 3), [last]);
    }
}

#[test]
fn a_music_can_wait_for_the_end_of_the_current_one() {
    for mut library in libraries() {
        library.screens.insert(name("fader"), jukebox(FADER));
        let last = library.free_tables[&name("final_music")].rows[0]["music"].as_integer();
        let music = SoundName::Number(last.expect("a number"));
        let shelf = SceneShelf::new(Arc::new(library));
        let mut run = ScreenRun::open(&shelf, "fader", &SavedData::default(), Map::new());
        run.wait(1);
        assert_eq!(run.take_sounds(), [SoundOrder::ChangeMusic { music, ticks: 32 }]);
    }
}
