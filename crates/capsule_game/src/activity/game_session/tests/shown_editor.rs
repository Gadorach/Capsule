//! The editor of the menus over a game that is played, used with the mouse and the keyboard.

use std::fs;
use std::path::{Path, PathBuf};

use capsule_content::library::ContentLibrary;
use capsule_rehearsal::game::RehearsedGame as _;
use capsule_screen::input::ScreenButton;
use capsule_simulation::battle::UnitThreads;
use egui::{Context, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, Shape, Vec2};

use super::played_session::PlayedSession;
use crate::drawing::PictureLayout;
use crate::editor::{
    DefinitionFolder, EditedMod, EditorFolders, EditorRequest, EditorView, MenuEditor, NextScreen,
};
use crate::interface::InterfaceTexts;
use crate::screen::SeenPiece;

/// Width and height of the window, in pixels and in points.
pub const WINDOW: [u32; 2] = [960, 720];
/// The mod of the player, whose name comes before those of the mods of the repository that add screens.
const RECEIVER: &str = "My screens";
/// Ticks between two presses of the player, who leaves the film then the introduction.
const PRESS_EVERY: usize = 120;
/// Ticks the menu takes to come at most, and those it takes to stop moving.
const ARRIVAL: usize = 1200;
const REST: usize = 240;
/// A gear of the main menu, by its position in the file of the title.
pub const GEAR: usize = 43;

/// A screen of a game, with its editor.
pub struct ShownEditor {
    /// The game.
    pub game: PlayedSession,
    /// The editor.
    pub editor: MenuEditor,
    /// The texts.
    pub texts: InterfaceTexts,
    /// Where the editor writes.
    pub folders: EditorFolders,
    receiver: EditedMod,
    context: Context,
    /// What the editor has asked last.
    asked: Option<EditorRequest>,
    /// What is written in the window, and where.
    words: Vec<(String, Rect)>,
}

impl ShownEditor {
    /// Opens the editor over the main menu of a game that has just started.
    pub fn over_menu(library: ContentLibrary, folder: &Path) -> Self {
        Self::over(main_menu(library), folder)
    }

    /// Opens the editor over the screen of a game.
    pub fn over(mut game: PlayedSession, folder: &Path) -> Self {
        let session = game.session_mut();
        let library = session.library();
        let texts = InterfaceTexts::new(library.texts.clone(), Vec::new());
        let screen = session.screen().expect("a screen");
        let mods = folder.join("mods");
        let receiver = EditedMod::named(RECEIVER, &mods, &library.modifications).expect("a mod");
        Self {
            editor: MenuEditor::new(session.library(), screen, &texts),
            game,
            texts,
            folders: EditorFolders {
                game: DefinitionFolder(folder.join("definitions")),
                mods,
            },
            receiver,
            context: Context::default(),
            asked: None,
            words: Vec::new(),
        }
    }

    /// Goes to the screen that the editor has asked for, which the game knows.
    pub fn go(&mut self) {
        let next = self.asked_screen();
        show_screen(&mut self.game, &next);
        self.show(Event::PointerGone);
    }

    /// The screen that the editor has asked for.
    pub fn asked_screen(&mut self) -> NextScreen {
        match self.asked.take() {
            Some(EditorRequest::Show(next)) => next,
            other => panic!("another screen is not asked for: {other:?}"),
        }
    }

    /// Draws the editor once, with what the player does.
    pub fn show(&mut self, event: Event) {
        let [width, height] = WINDOW.map(|length| length as f32);
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(width, height))),
            events: vec![event],
            ..RawInput::default()
        };
        let mut view = EditorView {
            session: self.game.session_mut(),
            texts: &self.texts,
            layout: PictureLayout {
                corner: [0; 2],
                size: WINDOW,
                drawn: WINDOW,
            },
            folders: &self.folders,
            receiver: &self.receiver,
        };
        let editor = &mut self.editor;
        let mut asked = None;
        let mut shown = self.context.run_ui(input, |ui| {
            asked = editor.show(ui, &mut view).or(asked.take());
        });
        self.asked = asked.or(self.asked.take());
        self.words.clear();
        for shape in &shown.shapes {
            read(&shape.shape, shape.clip_rect, &mut self.words);
        }
        // Nothing draws the pictures of the panel.
        shown.textures_delta.clear();
    }

    /// Clicks on something that is written, the last one of those that are the same.
    pub fn click(&mut self, words: &str) {
        self.show(Event::PointerGone);
        let mut written = self.words.iter().rev();
        let found = written.find(|(text, _)| text == words);
        let place = found
            .unwrap_or_else(|| panic!("{words} is not written"))
            .1
            .center();
        self.drag(place, Vec2::ZERO);
        self.show(Event::PointerGone);
    }

    /// Clicks on something the game has a text for.
    pub fn click_text(&mut self, text: &str) {
        let words = self.texts.interface(text).to_owned();
        self.click(&words);
    }

    /// Takes what is at a place with the mouse and drops it further.
    pub fn drag(&mut self, from: Pos2, way: Vec2) {
        let button = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        // What is drawn for the first time does not see the mouse yet.
        self.show(Event::PointerGone);
        self.show(Event::PointerMoved(from));
        self.show(button(from, true));
        self.show(Event::PointerMoved(from + way));
        self.show(button(from + way, false));
    }

    /// Presses a key, with the one of the commands or alone.
    pub fn press(&mut self, modifiers: Modifiers, key: Key) {
        self.show(Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        });
    }

    /// The gear of the main menu, as the player sees it.
    pub fn gear(&mut self) -> SeenPiece {
        let mut pieces = seen_pieces(&mut self.game).into_iter();
        pieces.find(is_gear).expect("the gear")
    }

    /// The text of a definition that the editor has written in the folder of the game, or nothing.
    pub fn written(&self, kind: &str, name: &str) -> Option<String> {
        let folder = self.folders.game.0.join(kind);
        fs::read_to_string(folder.join(format!("{name}.toml"))).ok()
    }
}

/// Reads what is written in a shape.
fn read(shape: &Shape, seen: Rect, words: &mut Vec<(String, Rect)>) {
    match shape {
        Shape::Vec(shapes) => shapes.iter().for_each(|shape| read(shape, seen, words)),
        Shape::Text(text) => {
            let place = text.galley.rect.translate(text.pos.to_vec2());
            if seen.contains(place.center()) {
                words.push((text.galley.text().to_owned(), place));
            }
        }
        _ => {}
    }
}

/// Starts a game and leads it to its main menu, where nothing moves any more.
pub fn main_menu(library: ContentLibrary) -> PlayedSession {
    let mut game = PlayedSession::played(library, UnitThreads::One).expect("a game");
    for tick in 0..ARRIVAL {
        if seen_pieces(&mut game).iter().any(is_gear) {
            break;
        }
        let buttons: &[_] = if tick % PRESS_EVERY == 0 {
            &[ScreenButton::Confirm]
        } else {
            &[]
        };
        game.advance(buttons).expect("a title that goes on");
    }
    wait(&mut game);
    game
}

/// Lets a screen come.
pub fn wait(game: &mut PlayedSession) {
    for _ in 0..REST {
        game.advance(&[]).expect("a screen that waits");
    }
}

/// Opens a screen as the editor asks it.
pub fn show_screen(game: &mut PlayedSession, next: &NextScreen) {
    let session = game.session_mut();
    let shown = session.show(next.screen.clone(), next.arguments.clone());
    shown
        .and_then(|()| session.settle())
        .expect("a screen that opens alone");
    wait(game);
}

/// What the screen shows, if there is one.
pub fn seen_pieces(game: &mut PlayedSession) -> Vec<SeenPiece> {
    let [width, height] = WINDOW.map(|length| length as f32);
    let screen = game.session_mut().screen();
    screen.map_or_else(Vec::new, |screen| screen.seen_pieces(width / height))
}

/// Whether something is the gear of the main menu.
pub fn is_gear(piece: &SeenPiece) -> bool {
    let name = piece.piece.of_file();
    name.is_some_and(|name| name.file.file.as_str() == "stff.pzz" && name.piece == GEAR)
}

/// A folder of a test that writes, which nothing else has.
pub fn folder(test: &str, number: usize) -> PathBuf {
    std::env::temp_dir().join(format!("capsule_{test}_{}_{number}", std::process::id()))
}
