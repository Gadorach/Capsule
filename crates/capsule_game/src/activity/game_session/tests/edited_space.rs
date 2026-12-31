//! The editor of the screens seen from anywhere, and the screens the player makes with it.

use std::fs;
use std::path::Path;

use capsule_content::definition::RetouchDefinition;
use capsule_content::definition::contents::{ScreenContents, ScreenGoal};
use capsule_content::layer::typed_text;
use capsule_content::library::ContentLibrary;
use capsule_content::modification::ContentChoices;
use capsule_rehearsal::game::RehearsedGame as _;
use capsule_screen::input::ScreenButton;
use egui::{Event, Key, Modifiers, Pos2, Vec2};
use serde::Deserialize;

use super::played_session::PlayedSession;
use super::shown_editor::{GEAR, ShownEditor, WINDOW, folder, main_menu, seen_pieces, show_screen, wait};
use crate::editor::NextScreen;
use crate::screen::{ScreenPiece, SeenPiece};
use crate::tested_discs::{discs, library, library_among, library_with};

/// What the player calls their screen, and what its files are called.
const NAME: &str = "Test room";
const ROOM: &str = "test_room";
const COPY: &str = "copy";
/// Shares of the picture that something that has just come has, and how far from the middle it can be.
const SEEN_SIDES: std::ops::RangeInclusive<f32> = 0.05..=0.7;
const REACH: f32 = 0.1;
/// Ticks something new takes to come at most.
const COMING: usize = 60;

/// The pieces of an entry of the main menu that are seen until it is chosen, those after the first one going along with it.
const ENTRY: [&str; 2] = ["globe", "globe_ring"];
/// How far the mouse takes the entry, in points.
const WAY: Vec2 = Vec2::new(80.0, -40.0);

/// What a mod says of the contents of a screen.
#[derive(Deserialize)]
struct Contents {
    contents: ScreenContents,
}

/// Everything a disc has, with the mods the editor has written.
fn library_of(disc: &Path, folder: &Path) -> ContentLibrary {
    library_with(disc, folder.join("mods"), ContentChoices::default()).expect("the content with the mod")
}

/// The words of the title of a screen.
fn title(editor: &ShownEditor, screen: &str) -> String {
    let id = screen.parse().expect("a name");
    let name = &editor.game.library().screens[&id].name;
    editor.texts.definition(name, &id).to_owned()
}

/// The text of a definition that the editor has written in the mod of the player, or nothing.
fn written_in_mod(editor: &ShownEditor, kind: &str, name: &str) -> Option<String> {
    let mods = fs::read_dir(&editor.folders.mods).ok()?;
    let mut mods = mods.map(|folder| folder.expect("a folder").path());
    let file = mods
        .next()?
        .join("content")
        .join(kind)
        .join(format!("{name}.toml"));
    fs::read_to_string(file).ok()
}

/// Makes a screen from the list of the screens, and gives what goes there.
fn make(editor: &mut ShownEditor, name: &str, how: &str) -> NextScreen {
    let menu = title(editor, "title");
    editor.click(&menu);
    editor.click_text("name");
    editor.show(Event::Text(name.to_owned()));
    editor.click_text(how);
    editor.asked_screen()
}

/// Adds something from the menu of what can be added, and checks that the player sees it well.
fn add(editor: &mut ShownEditor, what: &str) {
    editor.click_text("add");
    editor.click_text(what);
    for _ in 0..COMING {
        editor.game.advance(&[]).expect("a screen that goes on");
        editor.show(Event::PointerGone);
    }
    let pieces = seen_pieces(&mut editor.game);
    let [first, last] = pieces.last().expect("something new").corners();
    let side = (last - first).max_element();
    assert!(SEEN_SIDES.contains(&side), "{what} has a side of {side}");
    let reach = (first.midpoint(last) - 0.5).abs().max_element();
    assert!(reach < REACH, "{what} is {reach} from the middle");
}

fn press(game: &mut PlayedSession, button: ScreenButton) {
    game.advance(&[button]).expect("a screen that goes on");
    wait(game);
}

#[test]
fn a_piece_moves_along_an_axis_and_comes_back() {
    for (number, disc) in discs().into_iter().enumerate() {
        let folder = folder("edited_space", number);
        let mut menu = ShownEditor::over_menu(library(&disc).expect("the content"), &folder);
        let start = menu.gear();
        menu.editor.show_space(true);
        menu.editor.select(start.piece.clone());
        let centre = Pos2::from(WINDOW.map(|length| length as f32 / 2.0));
        menu.show(Event::PointerGone);
        menu.show(Event::PointerMoved(centre));
        for key in [Key::G, Key::X] {
            menu.press(Modifiers::NONE, key);
        }
        menu.show(Event::Text("4".to_owned()));
        menu.press(Modifiers::NONE, Key::Enter);
        assert_ne!(menu.gear().corners(), start.corners());

        menu.press(Modifiers::COMMAND, Key::S);
        assert!(menu.editor.is_saved());
        let text = menu.written("retouches", "title_stff_pzz_0").expect("a retouch");
        let written: RetouchDefinition = typed_text(&text).expect("a valid definition");
        let retouch = written.pieces.values().next().expect("a piece");
        assert_eq!(retouch.shift, [4.0, 0.0, 0.0]);
        assert!(written.pieces.keys().all(|piece| piece.0 == GEAR));

        menu.press(Modifiers::COMMAND, Key::Z);
        assert_eq!(menu.gear().corners(), start.corners());
        menu.press(Modifiers::COMMAND, Key::Y);
        assert_ne!(menu.gear().corners(), start.corners());

        // A copy of the screen is changed as it is, in the mod that has it.
        let copy = make(&mut menu, COPY, "copy_screen");
        assert_eq!(copy.screen.as_str(), COPY);
        let screen = written_in_mod(&menu, "screens", COPY).expect("the copy");
        assert!(screen.contains("based_on = \"title\""), "{screen}");
        let text = written_in_mod(&menu, "retouches", "copy_stff_pzz_0").expect("a retouch");
        let of_copy: RetouchDefinition = typed_text(&text).expect("a valid definition");
        assert_eq!(of_copy.pieces, written.pieces);
        fs::remove_dir_all(&folder).expect("a folder that can be removed");
    }
}

/// The middle of a piece that a mod has added, in points.
fn middle(editor: &mut ShownEditor, name: &str) -> Pos2 {
    let name = ScreenPiece::Added(name.to_owned());
    let pieces = seen_pieces(&mut editor.game);
    let piece: &SeenPiece = pieces
        .iter()
        .find(|piece| piece.piece == name)
        .expect("the piece");
    let [first, last] = piece.corners();
    let [width, height] = WINDOW.map(|length| length as f32);
    let middle = first.midpoint(last);
    Pos2::new(middle.x * width, middle.y * height)
}

#[test]
fn an_entry_of_the_main_menu_moves_as_a_whole_and_stays_there() {
    for (number, disc) in discs().into_iter().enumerate() {
        let folder = folder("moved_entry", number);
        let own = folder.join("mods");
        let read = || {
            let folders = [Path::new("mods"), &own];
            library_among(&disc, &[], &folders, ContentChoices::default()).expect("the content")
        };
        let entry = |library: &ContentLibrary| {
            let title = &library.screens[&"title".parse().expect("a name")];
            title.contents.pieces.clone()
        };
        let library = read();
        let mut wanted = entry(&library);
        let mut menu = ShownEditor::over_menu(library, &folder);
        let starts = ENTRY.map(|name| middle(&mut menu, name));
        menu.drag(starts[0], WAY);
        menu.show(Event::PointerGone);
        for (name, start) in ENTRY.into_iter().zip(starts) {
            let way = middle(&mut menu, name) - start;
            assert!(
                (way - WAY).length() < WAY.length() / 4.0,
                "{name} has moved by {way}"
            );
        }
        menu.press(Modifiers::COMMAND, Key::S);
        assert!(menu.editor.is_saved());

        // Only the place of the globe is written, and everything is still there once the game reads its content again.
        let text = written_in_mod(&menu, "screens", "title").expect("the main menu");
        let written: toml::Table = toml::from_str(&text).expect("a table");
        let place = &written["contents"]["pieces"][ENTRY[0]]["place"];
        let place: [f32; 3] = place.clone().try_into().expect("a place");
        let kept = format!("[contents.pieces.{}]\nplace = {place:?}\n", ENTRY[0]);
        assert_eq!(
            toml::from_str::<toml::Table>(&kept).expect("a table"),
            written,
            "{text}"
        );
        let globe = wanted.get_mut(ENTRY[0]).expect("the globe");
        assert_ne!(globe.place.replace(place), Some(place));
        assert_eq!(entry(&read()), wanted);
        fs::remove_dir_all(&folder).expect("a folder that can be removed");
    }
}

#[test]
fn the_main_menu_leads_to_a_screen_that_the_player_has_made() {
    for (number, disc) in discs().into_iter().enumerate() {
        let folder = folder("made_screen", number);
        let mut editor = ShownEditor::over_menu(library(&disc).expect("the content"), &folder);
        editor.editor.show_space(true);
        editor.show(Event::PointerGone);
        let menu = title(&editor, "title");
        let next = make(&mut editor, NAME, "new_screen");
        assert_eq!(next.screen.as_str(), ROOM);
        assert!(next.ahead.is_some());

        // The game reads its content again, then goes there.
        let mut game = PlayedSession::played(library_of(&disc, &folder), Default::default()).expect("a game");
        show_screen(&mut game, &next);
        let mut editor = ShownEditor::over(game, &folder);
        editor.editor.show_space(true);
        editor.show(Event::PointerGone);
        add(&mut editor, "text");
        add(&mut editor, "borg");
        editor.press(Modifiers::COMMAND, Key::S);
        let room = written_in_mod(&editor, "screens", ROOM).expect("the screen");
        let room: ScreenContents = typed_text::<Contents>(&room).expect("valid contents").contents;
        assert_eq!(room.pieces.len(), 2);

        editor.press(Modifiers::NONE, Key::Delete);
        editor.click_text("lead_there");
        editor.click(&menu);
        editor.go();
        editor.press(Modifiers::COMMAND, Key::S);
        assert!(editor.editor.is_saved());
        let entry = written_in_mod(&editor, "screens", "title").expect("the main menu");
        let entry: ScreenContents = typed_text::<Contents>(&entry).expect("valid contents").contents;
        let choice = entry.choices.values().next().expect("a choice");
        assert!(matches!(&choice.goal, ScreenGoal::Open { screen, .. } if screen.as_str() == ROOM));

        let library = library_of(&disc, &folder);
        assert_eq!(library.screens[&next.screen].contents.pieces.len(), 1);
        let mut game = main_menu(library);
        press(&mut game, ScreenButton::Down);
        press(&mut game, ScreenButton::Confirm);
        assert_eq!(game.screen(), ROOM);
        press(&mut game, ScreenButton::Cancel);
        assert_eq!(game.screen(), "title");
        fs::remove_dir_all(&folder).expect("a folder that can be removed");
    }
}
