//! What is told of the screen besides its script, and the menus that make it.

use capsule_content::definition::contents::{FollowedContents, LayerPlace, ShownThing};
use egui::{RichText, Ui};

use super::MenuEditor;
use crate::editor::contents_panels::{ContentsTools, PieceSurroundings, ScreenMusic, ScreenPanelRequest};
use crate::editor::new_pieces::{rename_layer, rename_piece};
use crate::editor::pieces::layer_label;
use crate::editor::{EditorRequest, EditorView};
use crate::screen::{PieceName, ScreenPiece};

impl MenuEditor {
    /// Draws the menus of the screens and of what can be added.
    pub(super) fn show_menus(&mut self, ui: &mut Ui, view: &EditorView) -> Option<EditorRequest> {
        let library = view.session.library();
        let current = view.session.screen()?.id();
        let tools = ContentsTools {
            texts: view.texts,
            things: &self.things,
        };
        let going = self.screens.show(ui, &tools, current);
        let own = library.screens.get(current);
        let added = tools.add_menu(ui, |file| {
            own.is_some_and(|screen| screen.scenes.values().any(|scene| scene == file))
        });
        let request = added.and_then(|added| self.add(added, view));
        going.and_then(|going| self.go(going, view)).or(request)
    }

    /// Whether the script of the screen plays the music of its contents.
    pub(super) fn follows_music(&self, view: &EditorView) -> bool {
        self.follows(view, FollowedContents::Music)
    }

    fn follows(&self, view: &EditorView, part: FollowedContents) -> bool {
        let screen = view
            .session
            .screen()
            .and_then(|screen| self.things.screen(screen.id()));
        screen.is_some_and(|screen| screen.follows.contains(&part))
    }

    /// Draws what changes in the contents: the selected piece of them, the selected layer, or the whole screen.
    pub(super) fn show_contents(&mut self, ui: &mut Ui, view: &EditorView) -> Option<EditorRequest> {
        let screen = view.edited_screen()?;
        let follows_choices = self.follows(view, FollowedContents::Choices);
        let before = screen.contents(&self.draft).into_owned();
        let mut contents = before.clone();
        let tools = ContentsTools {
            texts: view.texts,
            things: &self.things,
        };
        let selected = self.selected.as_ref().map(|selected| &selected.piece);
        let mut request = None;
        let mut is_removed = false;
        // The new name of the selected piece or of the selected layer.
        let mut renamed = None;
        match (selected, &self.layer) {
            (Some(ScreenPiece::Added(name)), _) => {
                let layers = self.world.layers.iter().map(|layer| layer.place.clone());
                let surroundings = PieceSurroundings {
                    layers: &layers.collect::<Vec<_>>(),
                    library: view.session.library(),
                    shelf: &mut self.shelf,
                    follows_choices,
                    world: &self.world,
                };
                let asked = tools.show_name(ui, name);
                if tools.show_piece(ui, name, &mut contents, surroundings) {
                    self.arriving.push(name.clone());
                }
                renamed = asked.filter(|to| rename_piece(&mut contents, name, to));
            }
            (Some(ScreenPiece::OfFile(_)), _) => {}
            (None, Some(place)) => {
                ui.label(RichText::new(layer_label(place, view.texts)).strong());
                if let LayerPlace::Added(name) = place
                    && let Some(layer) = contents.layers.get_mut(name)
                {
                    let asked = tools.show_name(ui, name);
                    tools.show_layer(ui, layer);
                    renamed = asked.filter(|to| rename_layer(&mut contents, name, to));
                    is_removed = ui.button(view.texts.interface("delete")).clicked();
                }
            }
            (None, None) => {
                let known = self.things.screen(screen.id)?;
                let music = ScreenMusic {
                    asked: view.session.screen().and_then(|screen| screen.asked_music()),
                    musics: &mut self.draft.changes.musics,
                };
                request = tools.show_screen(ui, known, &mut contents, music);
            }
        }
        if contents != before {
            screen.change_contents(&mut self.draft, |changed| *changed = contents);
        }
        if let Some(name) = renamed {
            if self.layer.is_some() {
                self.layer = Some(LayerPlace::Added(name));
            } else {
                self.selected = Some(screen.select(&self.draft, ScreenPiece::Added(name)));
            }
        }
        if is_removed {
            self.remove(view);
        }
        match request? {
            ScreenPanelRequest::Ask(question) => Some(EditorRequest::Ask(question)),
            ScreenPanelRequest::LeadFrom(from) => self.lead_from(&from, view),
        }
    }

    /// The piece of a file that a piece shows, if it does.
    pub(super) fn shown_file(&self, piece: &ScreenPiece, view: &EditorView) -> Option<PieceName> {
        match piece {
            ScreenPiece::OfFile(name) => Some(name.clone()),
            ScreenPiece::Added(name) => {
                let screen = view.edited_screen()?;
                match &screen.contents(&self.draft).pieces.get(name)?.shows {
                    ShownThing::Piece(shown) => Some(PieceName::new(&shown.scene, shown.piece)),
                    ShownThing::Picture(_)
                    | ShownThing::Text { .. }
                    | ShownThing::Ring(_)
                    | ShownThing::Borg { .. } => None,
                }
            }
        }
    }
}
