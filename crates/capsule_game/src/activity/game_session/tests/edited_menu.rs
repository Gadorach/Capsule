//! The editor of the menus, used with the mouse and the keyboard.

use std::fs;

use capsule_content::definition::RetouchDefinition;
use capsule_content::definition::common::{DefinitionId, ListPosition};
use capsule_content::layer::typed_text;
use egui::{Key, Modifiers, Pos2, Vec2};

use super::shown_editor::{GEAR, ShownEditor, WINDOW, folder, is_gear, seen_pieces};
use crate::screen::SeenPiece;
use crate::tested_discs::{discs, library};

/// What the retouch of the gear is written in.
const RETOUCHED: &str = "title_stff_pzz_0";
/// How far the mouse takes it, in points.
const MOVE: Vec2 = Vec2::new(48.0, -36.0);
/// What the perspective can change in the way it goes, in shares of the picture.
const TOLERANCE: f32 = 0.01;
/// Places of a piece that are tried along each side, to find one that no smaller piece hides.
const TRIES: usize = 12;

/// A place where the mouse takes the gear.
fn grip(menu: &mut ShownEditor) -> Pos2 {
    let pieces = seen_pieces(&mut menu.game);
    let [first, last] = menu.gear().corners();
    let step = (last - first) / TRIES as f32;
    let places = (0..TRIES * TRIES).map(|number| {
        let steps = glam::Vec2::new((number % TRIES) as f32, (number / TRIES) as f32);
        first + steps * step
    });
    let taken = |place: glam::Vec2| {
        let found = pieces.iter().filter(|piece| piece.covers(place));
        found.min_by(|one, other| one.extent().total_cmp(&other.extent()))
    };
    let mut places = places.filter(|place| taken(*place).is_some_and(is_gear));
    let place = places.next().expect("a part of the gear that is seen");
    let [x, y] = [place.x * WINDOW[0] as f32, place.y * WINDOW[1] as f32];
    Pos2::new(x, y)
}

/// What is written for the gear, or nothing.
fn written(menu: &ShownEditor) -> Option<RetouchDefinition> {
    let text = menu.written("retouches", RETOUCHED)?;
    Some(typed_text(&text).expect("a valid definition"))
}

fn is_near(one: &SeenPiece, other: [glam::Vec2; 2]) -> bool {
    let corners = one.corners().into_iter().zip(other);
    corners
        .into_iter()
        .all(|(one, other)| one.distance(other) < TOLERANCE)
}

#[test]
fn a_piece_goes_with_the_mouse_and_stays_there_the_next_time() {
    for (number, disc) in discs().into_iter().enumerate() {
        let folder = folder("edited_menu", number);
        let mut menu = ShownEditor::over_menu(library(&disc).expect("the content"), &folder);
        let [width, height] = WINDOW.map(|length| length as f32);
        let way = glam::Vec2::new(MOVE.x / width, MOVE.y / height);
        let start = menu.gear().corners();
        let expected = start.map(|corner| corner + way);

        let grip = grip(&mut menu);
        menu.drag(grip, MOVE);
        assert!(
            is_near(&menu.gear(), expected),
            "the gear does not follow the mouse"
        );
        assert_eq!(written(&menu), None);

        menu.press(Modifiers::COMMAND, Key::S);
        assert!(menu.editor.is_saved());
        let retouch = written(&menu).expect("a retouch");
        assert_eq!(retouch.screen.as_ref().map(DefinitionId::as_str), Some("title"));
        assert!(retouch.pieces.keys().eq([&ListPosition(GEAR)]));

        let mut library = library(&disc).expect("the content");
        library
            .retouches
            .insert(RETOUCHED.parse().expect("a name"), retouch);
        let mut again = ShownEditor::over_menu(library, &folder);
        assert!(is_near(&again.gear(), expected), "the gear is back at its place");

        menu.press(Modifiers::COMMAND, Key::Z);
        menu.press(Modifiers::COMMAND, Key::S);
        assert!(is_near(&menu.gear(), start), "the gear does not come back");
        assert_eq!(written(&menu), None);
        fs::remove_dir_all(&folder).expect("a folder that can be removed");
    }
}
