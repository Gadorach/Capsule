//! What is told of the screen and of the piece the player works on.

use capsule_modelling::transform::GestureKind;
use egui::{Align2, Button, Id, ScrollArea, Ui, Vec2, Window};

use super::MenuEditor;
use crate::editor::{EditorRequest, EditorView, MusicPanel, PicturesPanel, PicturesRequest, PiecePanel};
use crate::interface::InterfaceTexts;
use crate::panel_look::{Icon, PanelStyle};
use crate::screen::SeenPiece;

const WIDTH: f32 = 310.0;
/// Space between the panel and the sides of the window.
const MARGIN: f32 = 8.0;
/// Space the panel leaves under it at least.
const SPACE_BELOW: f32 = 48.0;
/// What the handles can do, with the text of each one.
const TOOLS: [(GestureKind, Icon, &str); 3] = [
    (GestureKind::Move, Icon::Move, "move"),
    (GestureKind::Turn, Icon::Turn, "turn"),
    (GestureKind::Scale, Icon::Resize, "resize"),
];

impl MenuEditor {
    /// Draws the panel over the picture of the player.
    pub(super) fn show_panel(
        &mut self,
        ui: &Ui,
        view: &EditorView,
        pieces: &[SeenPiece],
    ) -> Option<EditorRequest> {
        let texts = view.texts;
        let area = ui.available_rect_before_wrap();
        let height = area.height() - SPACE_BELOW;
        let panel = Window::new(texts.interface("menu_editor"))
            .id(Id::unique("menu editor"))
            .pivot(Align2::RIGHT_TOP)
            .default_pos(area.right_top() + Vec2::new(-MARGIN, MARGIN))
            .constrain_to(area)
            .default_width(WIDTH)
            .resizable(false);
        let panel = PanelStyle::with(ui.ctx(), || {
            panel.show(ui.ctx(), |ui| {
                ui.set_width(WIDTH);
                // A window has the height of when it was opened otherwise.
                ui.set_max_height(height);
                let list = ScrollArea::vertical().id_salt("menu editor");
                let shown = list.show(ui, |ui| {
                    let request = ui.horizontal_wrapped(|ui| self.show_menus(ui, view)).inner;
                    ui.horizontal(|ui| {
                        self.show_history(ui, texts);
                        ui.separator();
                        self.show_tools(ui, texts);
                        ui.separator();
                        if ui.button(texts.interface("space_view")).clicked() {
                            self.show_space(true);
                        }
                    });
                    let request = self.show_parts(ui, view, pieces).or(request);
                    self.show_list(ui, view, pieces);
                    request
                });
                shown.inner
            })
        });
        panel?.inner?
    }

    /// Draws what is told of the screen and of the selected piece.
    pub(super) fn show_parts(
        &mut self,
        ui: &mut Ui,
        view: &EditorView,
        pieces: &[SeenPiece],
    ) -> Option<EditorRequest> {
        let texts = view.texts;
        let save = Button::new(texts.interface("save"));
        if ui.add_enabled(!self.is_saved(), save).clicked() {
            self.save(view.session.library(), view.folders, texts, view.receiver);
        }
        if let Some((message, is_failure)) = &self.message {
            if *is_failure {
                ui.colored_label(ui.visuals().error_fg_color, message);
            } else {
                ui.weak(message);
            }
        }
        let mut request = None;
        ui.separator();
        if let Some(asked) = view.session.screen()?.asked_music()
            && !self.follows_music(view)
        {
            let library = view.session.library();
            let music = MusicPanel {
                texts,
                library,
                asked,
            };
            let question = music.show(ui, &mut self.draft.changes);
            request = question.map(EditorRequest::Ask).or(request);
            ui.separator();
        }
        let panel = PiecePanel {
            texts,
            screen: view.edited_screen()?,
            pieces,
        };
        if let Some(selected) = &mut self.selected {
            let root = self.world.root(&selected.piece);
            panel.show(ui, selected, &mut self.draft, &root);
        } else if self.layer.is_none() {
            ui.weak(texts.interface("click_a_piece"));
        }
        request = self.show_contents(ui, view).or(request);
        let Some(selected) = self.selected.as_ref().map(|selected| selected.piece.clone()) else {
            return request;
        };
        ui.horizontal(|ui| {
            if ui.button(texts.interface("duplicate")).clicked() {
                self.duplicate(view);
            }
            if ui.button(texts.interface("delete")).clicked() {
                self.remove(view);
            }
        });
        if let Some(piece) = self.shown_file(&selected, view) {
            let pictures = PicturesPanel { texts, piece: &piece };
            match pictures.show(ui, &mut self.shelf, &self.draft) {
                Some(PicturesRequest::Ask(question)) => request = Some(EditorRequest::Ask(question)),
                Some(PicturesRequest::Restore(name)) => self.shelf.restore(&name, &mut self.draft),
                None => {}
            }
        }
        request
    }

    /// Draws the list of the pieces the player sees.
    fn show_list(&mut self, ui: &mut Ui, view: &EditorView, pieces: &[SeenPiece]) {
        let Some(screen) = view.edited_screen() else {
            return;
        };
        ui.separator();
        let panel = PiecePanel {
            texts: view.texts,
            screen,
            pieces,
        };
        let mut piece = self.selected.as_ref().map(|selected| selected.piece.clone());
        self.pointed = panel.list(ui, &mut piece, &self.draft);
        self.take(piece, &screen);
    }

    /// Draws what the handles of the selected piece can do.
    pub(super) fn show_tools(&mut self, ui: &mut Ui, texts: &InterfaceTexts) {
        for (kind, icon, title) in TOOLS {
            let button = icon.choice(ui, self.tool == kind);
            if button.on_hover_text(texts.interface(title)).clicked() {
                self.tool = kind;
            }
        }
    }

    /// Draws what makes the screen go on, what goes back and what goes on.
    pub(super) fn show_history(&mut self, ui: &mut Ui, texts: &InterfaceTexts) {
        let run = if self.is_running { Icon::Pause } else { Icon::Play };
        self.is_running ^= run.button(ui).clicked();
        let steps = [
            (Icon::Undo, "undo", self.history.can_undo()),
            (Icon::Redo, "redo", self.history.can_redo()),
        ];
        for (icon, title, is_there) in steps {
            let button = ui.add_enabled_ui(is_there, |ui| icon.button(ui)).inner;
            if button.on_hover_text(texts.interface(title)).clicked() {
                if icon == Icon::Undo {
                    self.undo();
                } else {
                    self.redo();
                }
            }
        }
    }
}
