use std::path::Path;
use std::sync::Arc;

use capsule_authoring::bench::History;
use capsule_content::definition::common::DefinitionId;
use capsule_content::definition::contents::LayerPlace;
use capsule_content::library::ContentLibrary;
use capsule_render::renderer::DrawTarget;
use egui::{Key, KeyboardShortcut, Modifiers, Ui};
use tracing::warn;
use wgpu::CommandEncoder;

use super::adding::FileToAdd;
use super::space_panels::SpacePanels;
use crate::drawing::PicturePainter;
use crate::editor::contents_panels::{KnownThings, ScreensMenu};
use crate::editor::pieces::{EditedScreen, SelectedPiece};
use crate::editor::{
    EditDraft, EditorError, EditorQuestion, EditorRequest, EditorView, FileWatch, PictureCanvas, PictureShelf,
};
use crate::free_view::ViewKey;
use crate::interface::InterfaceTexts;
use crate::panel_look::{PanelStyle, UnsavedAnswer, UnsavedDialog};
use crate::screen::{NewMusic, ScreenPiece, ScreenView, SeenPiece, SpaceScreen};

const UNDO: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Z);
const REDO: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Y);
const DELETE: KeyboardShortcut = KeyboardShortcut::new(Modifiers::NONE, Key::Delete);
const DUPLICATE: KeyboardShortcut = KeyboardShortcut::new(Modifiers::SHIFT, Key::D);
const SAVE: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::S);

/// Changes the screen that is there, the player moving its pieces and choosing its pictures and its music.
#[derive(Debug)]
pub struct MenuEditor {
    pub(super) draft: EditDraft,
    /// The draft as it is written, or the one of the start.
    pub(super) saved: EditDraft,
    pub(super) history: History<EditDraft>,
    pub(super) shelf: PictureShelf,
    pub(super) watch: FileWatch,
    pub(super) selected: Option<SelectedPiece>,
    /// The piece under the mouse in the list.
    pub(super) pointed: Option<ScreenPiece>,
    /// Where everything is.
    pub(super) world: SpaceScreen,
    /// What shows the screen from anywhere, or nothing while it is seen as the player does.
    pub(super) space: Option<SpacePanels>,
    /// Whether the player leaves while something has not been written.
    is_leaving: bool,
    /// Whether the screen goes on, without anybody using it.
    pub(super) is_running: bool,
    /// Longest side of a picture that the graphics card can show, in pixels.
    pub(super) longest_side: usize,
    /// What happened last, and whether it is a failure.
    pub(super) message: Option<(String, bool)>,
    /// The screen that was there last.
    screen: Option<DefinitionId>,
    /// What the player chooses among.
    pub(super) things: KnownThings,
    pub(super) screens: ScreensMenu,
    /// The layer the player works on, instead of a piece.
    pub(super) layer: Option<LayerPlace>,
    /// The pieces that have just been added, until the screen shows them.
    pub(super) arriving: Vec<String>,
    /// The file the player has just chosen for the screen.
    pub(super) file_to_add: Option<FileToAdd>,
    /// Whether the game has read its content again since the editor was shown.
    is_behind: bool,
    /// Whether the mod has something that it did not have the last time it was asked.
    pub(super) has_written: bool,
}

impl MenuEditor {
    /// Opens the editor on a screen.
    pub fn new(library: &Arc<ContentLibrary>, screen: &ScreenView, texts: &InterfaceTexts) -> Self {
        let draft = EditDraft {
            changes: ScreenView::changes(screen),
            ..EditDraft::default()
        };
        Self {
            saved: draft.clone(),
            history: History::new(draft.clone()),
            draft,
            shelf: PictureShelf::new(Arc::clone(library)),
            watch: FileWatch::default(),
            selected: None,
            pointed: None,
            world: SpaceScreen::default(),
            space: None,
            is_leaving: false,
            is_running: false,
            longest_side: usize::MAX,
            message: None,
            screen: None,
            things: KnownThings::of(library, texts),
            screens: ScreensMenu::default(),
            layer: None,
            arriving: Vec::new(),
            file_to_add: None,
            is_behind: false,
            has_written: false,
        }
    }

    /// Tells that the game has read its content again, with everything that was written.
    pub const fn catch_up(&mut self) {
        self.is_behind = true;
    }

    /// Whether the screen goes on while it is edited.
    pub const fn is_running(&self) -> bool {
        self.is_running
    }

    /// Whether everything the player has changed is written.
    pub fn is_saved(&self) -> bool {
        self.draft == self.saved
    }

    /// Shows the screen from anywhere, or as the player sees it.
    pub fn show_space(&mut self, is_shown: bool) {
        self.space = is_shown.then(|| self.space.take().unwrap_or_default());
    }

    /// Whether the screen is seen from anywhere, on the whole window.
    pub const fn is_in_space(&self) -> bool {
        self.space.is_some()
    }

    /// Whether the keys of the keypad move the view, instead of writing the numbers of a gesture.
    pub fn takes_keypad(&self) -> bool {
        self.space.as_ref().is_some_and(|space| !space.view.is_busy())
    }

    /// Remembers what a key of the keypad asks the view.
    pub fn press(&mut self, key: ViewKey) {
        if let Some(space) = &mut self.space {
            space.view.press(key);
        }
    }

    /// Selects a piece.
    pub fn select(&mut self, piece: ScreenPiece) {
        self.layer = None;
        self.selected = Some(SelectedPiece {
            piece,
            scope: Default::default(),
        });
    }

    /// Leaves what is being done, and tells whether there was nothing to leave.
    pub fn leave(&mut self) -> bool {
        let is_busy = self.space.as_ref().is_some_and(|space| space.view.is_busy());
        !is_busy && !std::mem::take(&mut self.is_leaving)
    }

    /// Asks what becomes of the changes that are not written before the editor is left, and tells whether there are none.
    pub fn close(&mut self) -> bool {
        self.is_leaving = !self.is_saved();
        !self.is_leaving
    }

    /// Takes whether the mod has something new since the last call.
    pub const fn take_written(&mut self) -> bool {
        std::mem::replace(&mut self.has_written, false)
    }

    /// Draws the screen from anywhere, once the editor has been shown.
    pub fn draw(
        &self,
        painter: &mut PicturePainter,
        encoder: &mut CommandEncoder,
        target: DrawTarget,
        screen: Option<&ScreenView>,
    ) {
        if let Some((space, screen)) = self.space.as_ref().zip(screen) {
            space.view.draw(painter, encoder, target, screen);
        }
    }

    /// Draws the editor over the picture of the game, and changes the screen at once.
    pub fn show(&mut self, ui: &Ui, view: &mut EditorView) -> Option<EditorRequest> {
        self.longest_side = ui.input(|input| input.max_texture_side);
        self.follow_screen(view);
        self.follow_files(ui.input(|input| input.time));
        let screen = view.session.screen()?;
        let pieces = screen.seen_pieces(view.aspect_ratio());
        self.world = screen.space(self.space.as_ref().and_then(|space| space.view.main.as_ref()));
        self.welcome(view);
        self.add_file(view);
        let request = if self.is_in_space() {
            self.show_space_panels(ui, view, &pieces)
        } else {
            self.touch(ui, view, &pieces);
            self.show_panel(ui, view, &pieces)
        };
        self.take_shortcuts(ui, view);
        let request = self.ask(ui, view).or(request);
        let is_held = ui.input(|input| input.pointer.any_down()) || ui.ctx().text_edit_focused();
        let is_going = self.space.as_ref().is_some_and(|space| space.view.is_busy());
        // What has just been added is not at its place yet.
        if !is_held && !is_going && self.arriving.is_empty() {
            self.history.follow(&self.draft);
        }
        let changed = view
            .session
            .screen_mut()
            .map(|screen| screen.change(&self.draft.changes));
        if let Some(Err(error)) = changed {
            self.tell(Err(error.into()));
        }
        request
    }

    /// Uses the file or the folder the player has chosen.
    pub fn answer(&mut self, question: EditorQuestion, path: &Path) {
        let outcome = match question {
            EditorQuestion::NewPicture(name) => self.replace(name, path),
            EditorQuestion::NewPictures(file) => self.replace_all(&file, path),
            EditorQuestion::Copy(name) => self.export(&name, path),
            EditorQuestion::Copies(file) => self.export_all(&file, path),
            EditorQuestion::NewMusic(asked) => {
                let music = NewMusic::File(path.to_owned());
                self.draft.changes.musics.set(asked, Some(music));
                Ok(())
            }
            EditorQuestion::AddPicture => {
                self.file_to_add = Some(FileToAdd::Picture(path.to_owned()));
                Ok(())
            }
            EditorQuestion::AddModel => {
                self.file_to_add = Some(FileToAdd::Model(path.to_owned()));
                Ok(())
            }
        };
        self.history.follow(&self.draft);
        self.tell(outcome);
    }

    /// Forgets the pieces of a screen that is not there any more, and what the game has read since then.
    fn follow_screen(&mut self, view: &EditorView) {
        let Some(screen) = view.session.screen() else {
            return;
        };
        if std::mem::take(&mut self.is_behind) {
            let new = Self::new(view.session.library(), screen, view.texts);
            let former = std::mem::replace(self, new);
            self.space = former.space;
            self.is_running = former.is_running;
            self.screen = former.screen;
            self.arriving = former.arriving;
        }
        if self.screen.as_ref() == Some(screen.id()) {
            return;
        }
        if self.screen.replace(screen.id().clone()).is_some() {
            (self.selected, self.pointed, self.layer) = (None, None, None);
        }
        if let Some(space) = &mut self.space {
            space.view.leave_screen();
        }
    }

    /// Follows the mouse on the picture.
    fn touch(&mut self, ui: &Ui, view: &EditorView, pieces: &[SeenPiece]) {
        let Some(screen) = view.edited_screen() else {
            return;
        };
        let canvas = PictureCanvas {
            picture: view.picture(ui.ctx().pixels_per_point()),
            pieces,
            pointed: self.pointed.as_ref(),
        };
        let mut piece = self.selected.as_ref().map(|selected| selected.piece.clone());
        let moved = canvas.show(ui, &mut piece);
        self.take(piece, &screen);
        if let Some((moved, selected)) = moved.zip(self.selected.as_ref()) {
            let root = self.world.root(&selected.piece);
            if let Some(before) = screen.values(&self.draft, &selected.piece, &root) {
                let mut after = before;
                after.place += moved;
                screen.change(&mut self.draft, selected, [&before, &after]);
            }
        }
    }

    /// Selects another piece, or none.
    pub(super) fn take(&mut self, piece: Option<ScreenPiece>, screen: &EditedScreen) {
        let is_same = self.selected.as_ref().map(|selected| &selected.piece) == piece.as_ref();
        if !is_same {
            self.selected = piece.map(|piece| screen.select(&self.draft, piece));
            self.layer = None;
        }
    }

    /// Asks what becomes of the changes, and leaves once the player has said it.
    fn ask(&mut self, ui: &Ui, view: &EditorView) -> Option<EditorRequest> {
        if !self.is_leaving {
            return None;
        }
        let screen = view.session.screen()?.id();
        let dialog = UnsavedDialog {
            texts: view.texts,
            name: self.things.screen(screen).map_or("", |screen| &screen.label),
        };
        let answer = PanelStyle::with(ui.ctx(), || dialog.show(ui))?;
        self.is_leaving = false;
        match answer {
            UnsavedAnswer::Save => {
                self.save(view.session.library(), view.folders, view.texts, view.receiver);
            }
            UnsavedAnswer::Discard => self.draft = self.saved.clone(),
            UnsavedAnswer::Stay => return None,
        }
        self.is_saved().then_some(EditorRequest::Close)
    }

    fn take_shortcuts(&mut self, ui: &Ui, view: &EditorView) {
        let pressed = |shortcut| ui.input_mut(|input| input.consume_shortcut(&shortcut));
        if pressed(UNDO) {
            self.undo();
        }
        if pressed(REDO) {
            self.redo();
        }
        let is_free = !ui.ctx().egui_wants_keyboard_input()
            && self.space.as_ref().is_none_or(|space| !space.view.is_busy());
        if is_free && pressed(DELETE) {
            self.remove(view);
        }
        if is_free && pressed(DUPLICATE) {
            self.duplicate(view);
        }
        if pressed(SAVE) && !self.is_saved() {
            self.save(view.session.library(), view.folders, view.texts, view.receiver);
        }
    }

    pub(super) fn undo(&mut self) {
        // What is not settled yet is the last thing the player has done.
        self.history.follow(&self.draft);
        if self.history.undo() {
            self.draft.clone_from(self.history.current());
        }
    }

    pub(super) fn redo(&mut self) {
        if self.history.redo() {
            self.draft.clone_from(self.history.current());
        }
    }

    pub(super) fn tell(&mut self, outcome: Result<(), EditorError>) {
        self.message = outcome.err().map(|error| {
            let error = anyhow::Error::from(error);
            warn!("the editor cannot do it: {error:?}");
            (format!("{error:#}"), true)
        });
    }
}
