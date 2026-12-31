//! The collection.

use capsule_screen::input::ScreenButton;
use capsule_screen::player::ScreenRequest;
use capsule_screen::saved::SavedData;
use capsule_screen::shelf::SceneShelf;
use rhai::Map;

use super::screen_run::{ScreenRun, saved_with, shelves};

const COLLECTION: &str = "collection";
/// Ticks the page takes to open, and to go away.
const READY: usize = 60;
/// Lines of the page.
const LINES: usize = 13;
/// Two borgs once owned, and a last one that was only seen, by their numbers.
const KNOWN: &str = r#"#{
    known: #{ owned: #{ "15": ["normal"], "16": ["gold"] }, seen: #{ "15": ["normal"], "16": ["gold"], "19": ["normal"] } },
}"#;
const FIRST_OWNED: &str = "pl0000";
const LAST_SEEN: &str = "pl0004";

struct Collection {
    run: ScreenRun,
}

impl Collection {
    fn open(shelf: &SceneShelf, saved: &SavedData) -> Self {
        let mut run = ScreenRun::open(shelf, COLLECTION, saved, Map::new());
        run.wait(READY);
        Self { run }
    }

    fn press(&mut self, button: ScreenButton, times: usize) {
        for _ in 0..times {
            self.run.press(button);
        }
    }

    /// The borg whose sheet opens and whether the player owns it, or nothing when it was never seen.
    fn look(&mut self) -> Option<(String, bool)> {
        self.run.press(ScreenButton::Confirm);
        self.run.wait(READY);
        let request = self.run.request.take()?;
        let ScreenRequest::Visit { screen, arguments } = request else {
            panic!("the collection leaves");
        };
        assert_eq!(screen.as_str(), "borg_sheet");
        let thing: Map = arguments["thing"].clone().cast();
        let is_owner = arguments["is_owner"].as_bool().expect("a yes or a no");
        Some((thing["borg"].to_string(), is_owner))
    }
}

fn owned(borg: &str) -> Option<(String, bool)> {
    Some((borg.to_owned(), true))
}

fn seen(borg: &str) -> Option<(String, bool)> {
    Some((borg.to_owned(), false))
}

#[test]
fn the_collection_opens_without_any_save() {
    for shelf in shelves() {
        let mut collection = Collection::open(shelf, &SavedData::default());
        assert_eq!(collection.look(), None);
        // A page without any known borg has a single line to stop at.
        collection.press(ScreenButton::Down, 1);
        assert_eq!(collection.look(), None);
        collection.press(ScreenButton::Cancel, 1);
        collection.run.wait(READY);
        let request = collection.run.request;
        assert!(matches!(request, Some(ScreenRequest::Open { screen, .. }) if screen.as_str() == "title"));
    }
}

#[test]
fn only_the_borgs_the_player_knows_have_a_sheet() {
    for shelf in shelves() {
        let mut collection = Collection::open(shelf, &saved_with("campaign", KNOWN));
        assert_eq!(collection.look(), None);
        collection.press(ScreenButton::Down, 14);
        assert_eq!(collection.look(), owned(FIRST_OWNED));
        collection.press(ScreenButton::Down, 2);
        assert_eq!(collection.look(), None);
        collection.press(ScreenButton::Down, 2);
        assert_eq!(collection.look(), seen(LAST_SEEN));
    }
}

#[test]
fn the_bar_goes_around_the_list_line_by_line_and_page_by_page() {
    for shelf in shelves() {
        let mut collection = Collection::open(shelf, &saved_with("campaign", KNOWN));
        collection.press(ScreenButton::Up, 1);
        assert_eq!(collection.look(), seen(LAST_SEEN));
        collection.press(ScreenButton::Down, 1);
        collection.press(ScreenButton::Left, 1);
        assert_eq!(collection.look(), seen(LAST_SEEN));
        collection.press(ScreenButton::Right, 1);
        // One line further than the first page, then the end of the list.
        collection.press(ScreenButton::Right, 1);
        collection.press(ScreenButton::Down, 1);
        assert_eq!(collection.look(), owned(FIRST_OWNED));
        collection.press(ScreenButton::Right, 1);
        assert_eq!(collection.look(), seen(LAST_SEEN));
        collection.press(ScreenButton::Left, 1);
        collection.press(ScreenButton::Down, LINES);
        assert_eq!(collection.look(), seen(LAST_SEEN));
    }
}

#[test]
fn the_bar_stays_on_its_borg_in_every_order() {
    for shelf in shelves() {
        let mut collection = Collection::open(shelf, &saved_with("campaign", KNOWN));
        collection.press(ScreenButton::Down, 14);
        for _ in 0..4 {
            collection.press(ScreenButton::Other, 1);
            assert_eq!(collection.look(), owned(FIRST_OWNED));
        }
        // Those never seen come last, so that a page after a known borg has none.
        collection.press(ScreenButton::Other, 3);
        collection.press(ScreenButton::Right, 1);
        assert_eq!(collection.look(), None);
    }
}
