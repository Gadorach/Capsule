//! What the player adds to the screens without any script.

use std::sync::Arc;

use capsule_content::definition::common::DefinitionId;
use capsule_content::definition::contents::ScreenContents;
use capsule_content::library::ContentLibrary;
use capsule_screen::board::SoundOrder;
use capsule_screen::input::ScreenButton;
use capsule_screen::player::{ScreenOpening, ScreenRequest};
use capsule_screen::saved::SavedData;
use capsule_screen::shelf::SceneShelf;
use rhai::Map;

use super::screen_run::{ScreenRun, libraries};

const TITLE: &str = "title";
/// The screen of the player.
const OWN: &str = "own";
/// Ticks a screen takes to open, and to go away.
const READY: usize = 120;
/// An entry under the gears of the main menu.
const ENTRY: &str = r#"
[layers.front]

[pieces.entry]
layer = "front"
place = [320, -428, 0]
shows = { text = { style = "menus", words = { en = "Own" } } }

[choices.entry]
piece = "entry"
goal = { open = { screen = "own", arguments = { from = "title" } } }
"#;
/// An entry in the room itself, with words around it and a label as the gears have.
const DRESSED_ENTRY: &str = r#"
[pieces.ball]
layer = 0
place = [-760, 160, 800]
shows = { piece = { scene = { file = "stff.pzz", entry = 0 }, piece = 43 } }

[pieces.around]
layer = 0
place = [-760, 160, 800]
shows = { ring = { style = "menus", words = { en = "Own" }, radius = 71, gap = 25 } }

[pieces.label]
layer = 3
place = [-760, 250, 850]
shows = { text = { style = "menus", words = { en = "Own" } } }

[choices.ball]
piece = "ball"
turn = 2
ring = "around"
ring_turn = -3
label = "label"
goal = { visit = { screen = "own" } }
"#;
/// The red ring that goes around the chosen gear.
const CURSOR: usize = 56;
/// Two choices one above the other, the lower one being beyond the way back, and something that cannot be chosen.
const OWN_CONTENTS: &str = r#"
music = 24
back = "close"

[layers.front]

[pieces.high]
layer = "front"
place = [320, -100, 0]
colour = [0.5, 1, 1]
shows = { text = { style = "menus", words = { en = "Garage" } } }

[pieces.low]
layer = "front"
place = [340, -300, 0]
shows = { text = { style = "menus", words = { en = "Collection" } } }

[pieces.gear]
layer = "front"
place = [100, -200, 0]
shows = { piece = { scene = { file = "stff.pzz", entry = 0 }, piece = 43 } }

[choices.low]
piece = "low"
order = 1
goal = { visit = { screen = "collection" } }

[choices.high]
piece = "high"
goal = { open = { screen = "garage", arguments = { page = "crystals" } } }
"#;

fn id(name: &str) -> DefinitionId {
    name.parse().expect("a valid name")
}

fn contents(written: &str) -> ScreenContents {
    toml::from_str(written).expect("valid contents")
}

/// The game of each disc, with a screen of the player and an entry of the main menu that leads there.
fn shelves() -> Vec<SceneShelf> {
    shelves_with(ENTRY)
}

/// The same with another entry of the main menu.
fn shelves_with(entry: &str) -> Vec<SceneShelf> {
    let filled = libraries().into_iter().map(|mut library: ContentLibrary| {
        let mut own = library.screens[&id("blank")].clone();
        own.contents = contents(OWN_CONTENTS);
        library.screens.insert(id(OWN), own);
        let title = library.screens.get_mut(&id(TITLE));
        title.expect("the title").contents = contents(entry);
        SceneShelf::new(Arc::new(library))
    });
    filled.collect()
}

fn open(shelf: &SceneShelf, screen: &str, can_close: bool) -> ScreenRun {
    let opening = ScreenOpening {
        can_close,
        ..ScreenOpening::new(id(screen), 1)
    };
    let mut run = ScreenRun::begin(shelf, opening);
    run.wait(READY);
    run
}

/// What the screen asks for once a button was pressed.
fn asked(run: &mut ScreenRun, button: ScreenButton) -> ScreenRequest {
    run.press(button);
    run.wait(READY);
    run.request.take().expect("another screen")
}

#[test]
fn an_entry_of_the_main_menu_leads_to_a_screen_of_the_player() {
    for shelf in shelves() {
        let mut run = open(&shelf, TITLE, false);
        run.press(ScreenButton::Down);
        let ScreenRequest::Open { screen, arguments } = asked(&mut run, ScreenButton::Confirm) else {
            panic!("the entry does not lead anywhere");
        };
        assert_eq!(screen.as_str(), OWN);
        assert_eq!(arguments["from"].clone().into_string().as_deref(), Ok(TITLE));
        // The gears are still there, from the entry too.
        let mut run = open(&shelf, TITLE, false);
        for button in [ScreenButton::Down, ScreenButton::Up] {
            run.press(button);
        }
        let ScreenRequest::Open { screen, .. } = asked(&mut run, ScreenButton::Confirm) else {
            panic!("the gear does not lead anywhere");
        };
        assert_ne!(screen.as_str(), OWN);
    }
}

/// Whether a piece of the contents is seen, and how much it is turned around itself.
fn look(run: &ScreenRun, piece: &str) -> (bool, f32) {
    run.player().read_board(|board| {
        let added = board.added.piece(piece).expect("a piece of the contents");
        let actor = added.actor().lock();
        (actor.is_visible, actor.spin.y)
    })
}

#[test]
fn an_entry_with_a_ring_and_a_label_is_chosen_as_a_gear_is() {
    let is_seen = |run: &ScreenRun, piece: &str| look(run, piece).0;
    for shelf in shelves_with(DRESSED_ENTRY) {
        let mut run = open(&shelf, TITLE, false);
        assert!(is_seen(&run, "ball") && is_seen(&run, "around") && !is_seen(&run, "label"));
        let turns = ["ball", "around"].map(|piece| look(&run, piece).1);
        run.wait(1);
        assert_eq!(
            ["ball", "around"].map(|piece| look(&run, piece).1),
            [turns[0] + 2.0, turns[1] - 3.0]
        );
        // The entry is on the left of the versus, which is on the left of the first gear.
        for _ in 0..2 {
            run.press(ScreenButton::Left);
        }
        assert!(is_seen(&run, "ball") && !is_seen(&run, "around") && is_seen(&run, "label"));
        assert_eq!(run.visible_pieces(CURSOR), 1);
        run.press(ScreenButton::Right);
        assert!(is_seen(&run, "around") && !is_seen(&run, "label"));
        run.press(ScreenButton::Left);
        assert!(matches!(
            asked(&mut run, ScreenButton::Confirm),
            ScreenRequest::Visit { screen, .. } if screen.as_str() == OWN
        ));
    }
}

#[test]
fn a_piece_goes_along_with_the_one_it_follows() {
    let place = |run: &ScreenRun, piece: &str| {
        run.player().read_board(|board| {
            let added = board.added.piece(piece).expect("a piece of the contents");
            added.actor().lock().place().round().to_array()
        })
    };
    for shelf in shelves_with(DRESSED_ENTRY) {
        let run = open(&shelf, TITLE, false);
        let mut told = contents(DRESSED_ENTRY);
        let mut tell = |change: &dyn Fn(&mut ScreenContents)| {
            change(&mut told);
            run.player().describe(&told).expect("valid contents");
            ["ball", "around", "label"].map(|piece| place(&run, piece))
        };
        let follow = |contents: &mut ScreenContents, piece: &str, followed: &str, place| {
            let piece = contents.pieces.get_mut(piece).expect("a piece");
            (piece.follows, piece.place) = (Some(followed.to_owned()), place);
        };
        let ball = [-760.0, 160.0, 800.0];
        let along = tell(&|contents| {
            follow(contents, "around", "ball", None);
            follow(contents, "label", "around", Some([0.0, 90.0, 50.0]));
        });
        assert_eq!(along, [ball, ball, [-760.0, 250.0, 850.0]]);
        // Only the place of the first one changes.
        let along = tell(&|contents| {
            contents.pieces.get_mut("ball").expect("the ball").place = Some([0.0, 10.0, 20.0]);
        });
        assert_eq!(along, [[0.0, 10.0, 20.0], [0.0, 10.0, 20.0], [0.0, 100.0, 70.0]]);
        // A piece whose circle has no start, or whose guide is gone, is where it tells.
        let lost = tell(&|contents| {
            follow(contents, "ball", "label", Some(ball));
            follow(contents, "around", "nobody", Some([1.0, 2.0, 3.0]));
        });
        assert_eq!(lost, [[-759.0, 252.0, 853.0], [1.0, 2.0, 3.0], [1.0, 92.0, 53.0]]);
        let turning = tell(&|contents| follow(contents, "around", "ball", Some([1.0, 2.0, 3.0])));
        assert_eq!(turning, [ball, [1.0, 2.0, 3.0], [0.0, 90.0, 50.0]]);
    }
}

#[test]
fn the_main_menu_goes_back_to_one_of_its_entries() {
    for shelf in shelves_with(DRESSED_ENTRY) {
        let opening = ScreenOpening {
            arguments: Map::from_iter([("selected".into(), "ball".into())]),
            ..ScreenOpening::new(id(TITLE), 1)
        };
        let mut run = ScreenRun::begin(&shelf, opening);
        run.wait(READY);
        assert!(look(&run, "label").0);
        assert!(matches!(
            asked(&mut run, ScreenButton::Confirm),
            ScreenRequest::Visit { .. }
        ));
    }
}

#[test]
fn a_screen_is_made_of_its_contents_alone() {
    for shelf in shelves() {
        let mut run = open(&shelf, OWN, true);
        let musics = run.take_sounds().into_iter();
        let musics = musics.filter(|order| matches!(order, SoundOrder::Music(_)));
        assert_eq!(musics.count(), 1);
        let ScreenRequest::Open { screen, arguments } = asked(&mut run, ScreenButton::Confirm) else {
            panic!("the first choice does not lead anywhere");
        };
        assert_eq!(screen.as_str(), "garage");
        assert_eq!(arguments["page"].clone().into_string().as_deref(), Ok("crystals"));

        let mut run = open(&shelf, OWN, true);
        run.press(ScreenButton::Down);
        let visited = asked(&mut run, ScreenButton::Confirm);
        assert!(matches!(visited, ScreenRequest::Visit { screen, .. } if screen.as_str() == "collection"));
        // The screen goes on after the visit, from the same choice.
        let visited = asked(&mut run, ScreenButton::Confirm);
        assert!(matches!(visited, ScreenRequest::Visit { .. }));
        assert!(matches!(
            asked(&mut run, ScreenButton::Cancel),
            ScreenRequest::Close
        ));
    }
}

#[test]
fn a_screen_that_came_over_nothing_goes_back_to_the_title() {
    for shelf in shelves() {
        let mut run = open(&shelf, OWN, false);
        let back = asked(&mut run, ScreenButton::Cancel);
        assert!(matches!(back, ScreenRequest::Open { screen, .. } if screen.as_str() == TITLE));
    }
}

/// Every screen that can be opened alone is, with what its definition gives it.
#[test]
fn the_screens_that_need_no_game_open_alone() {
    for shelf in shelves() {
        for (id, screen) in &shelf.library().screens {
            if screen.preview.needs_game {
                continue;
            }
            let arguments = rhai::serde::to_dynamic(&screen.preview.arguments).expect("arguments");
            let arguments: Map = arguments.cast();
            let mut run = ScreenRun::open(&shelf, id.as_str(), &SavedData::default(), arguments);
            run.wait(READY);
        }
    }
}
