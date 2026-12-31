use std::collections::BTreeSet;

use capsule_content::definition::contents::LayerPlace;
use egui::collapsing_header::CollapsingState;
use egui::{Button, Id, RichText, ScrollArea, TextEdit, Ui};

use super::space_view::{SpaceView, SpaceWork};
use crate::editor::pieces::{layer_label, piece_label};
use crate::panel_look::Icon;
use crate::screen::ScreenPiece;

/// The layers of the screen and their pieces, as a list.
#[derive(Debug, Clone, Default)]
pub struct ScreenTree {
    /// What the names have to have.
    search: String,
    /// The piece whose line was brought in sight last.
    revealed: Option<ScreenPiece>,
}

/// What the lines of the list change.
struct TreeLines<'a, 'work> {
    view: &'a mut SpaceView,
    work: &'a mut SpaceWork<'work>,
    /// The piece whose line has to be brought in sight, if any.
    to_reveal: Option<ScreenPiece>,
}

/// A layer in the list, or those of the hidden pieces that are on none.
struct TreeLayer {
    place: Option<LayerPlace>,
    /// Its pieces, those that are the most in front coming first, and whether each one is drawn.
    pieces: Vec<(ScreenPiece, bool)>,
}

impl ScreenTree {
    /// Draws the list, and gives the piece under the mouse.
    pub fn show(&mut self, ui: &mut Ui, view: &mut SpaceView, work: &mut SpaceWork) -> Option<ScreenPiece> {
        let texts = work.texts;
        let search = TextEdit::singleline(&mut self.search).hint_text(texts.interface("search"));
        ui.add(search.desired_width(f32::INFINITY));
        let searched = self.search.trim().to_lowercase();
        let selected = work.selected.as_ref().map(|selected| selected.piece.clone());
        let is_new = selected != self.revealed;
        self.revealed.clone_from(&selected);
        let mut lines = TreeLines {
            view,
            to_reveal: selected.filter(|_| is_new),
            work,
        };
        let mut pointed = None;
        let list = ScrollArea::vertical().auto_shrink(false).id_salt("screen tree");
        list.show(ui, |ui| {
            for mut layer in tree_layers(lines.work) {
                let is_found = |piece: &ScreenPiece| piece_label(piece).to_lowercase().contains(&searched);
                layer.pieces.retain(|(piece, _)| is_found(piece));
                if layer.pieces.is_empty() && !searched.is_empty() {
                    continue;
                }
                pointed = lines.show_layer(ui, &layer).or(pointed.take());
            }
        });
        pointed
    }
}

/// The layers, the last one that is drawn coming first.
fn tree_layers(work: &SpaceWork) -> Vec<TreeLayer> {
    let contents = work.screen.contents(work.draft);
    let mut layers: Vec<_> = work
        .world
        .layers
        .iter()
        .rev()
        .map(|layer| {
            let added = contents.pieces.iter().filter(|(_, piece)| piece.is_hidden);
            let hidden = added.filter(|(_, piece)| piece.layer == layer.place);
            let hidden = hidden.map(|(name, _)| (ScreenPiece::Added(name.clone()), false));
            let shown = layer.pieces.iter().rev().map(|piece| (piece.piece.clone(), true));
            // A script can show the same piece many times.
            let mut known = BTreeSet::new();
            TreeLayer {
                place: Some(layer.place.clone()),
                pieces: shown
                    .chain(hidden)
                    .filter(|(piece, _)| known.insert(piece.clone()))
                    .collect(),
            }
        })
        .collect();
    let retouches = &work.draft.changes.retouches;
    let hidden = retouches.hidden_on(work.screen.id);
    let hidden: Vec<_> = hidden.map(|piece| (piece.clone().into(), false)).collect();
    if !hidden.is_empty() {
        layers.push(TreeLayer {
            place: None,
            pieces: hidden,
        });
    }
    layers
}

impl TreeLines<'_, '_> {
    /// Draws a layer and its pieces, and gives the piece under the mouse.
    fn show_layer(&mut self, ui: &mut Ui, layer: &TreeLayer) -> Option<ScreenPiece> {
        let id = Id::unique("screen layer").with(&layer.place);
        let texts = self.work.texts;
        let title = layer.place.as_ref().map_or_else(
            || texts.interface("hidden").to_owned(),
            |place| layer_label(place, texts),
        );
        let mut state = CollapsingState::load_with_default_open(ui.ctx(), id, true);
        let has_revealed = |to_reveal: &ScreenPiece| layer.pieces.iter().any(|(piece, _)| piece == to_reveal);
        if self.to_reveal.as_ref().is_some_and(has_revealed) {
            state.set_open(true);
        }
        let header = state.show_header(ui, |ui| self.show_title(ui, layer, &title));
        let (.., body) = header.body(|ui| {
            let mut pointed = None;
            for (piece, is_visible) in &layer.pieces {
                pointed = self.show_piece(ui, piece, *is_visible).or(pointed);
            }
            pointed
        });
        body?.inner
    }

    fn show_title(&mut self, ui: &mut Ui, layer: &TreeLayer, title: &str) {
        let Self { view, work, .. } = self;
        if let Some(place) = &layer.place {
            let is_hidden = view.hidden.contains(place);
            let icon = if is_hidden { Icon::Hidden } else { Icon::Seen };
            if icon.bare(ui).clicked() {
                if is_hidden {
                    view.hidden.remove(place);
                } else {
                    view.hidden.insert(place.clone());
                }
            }
        }
        let is_selected = layer.place.is_some() && *work.layer == layer.place;
        let label = RichText::new(title).strong();
        if ui.selectable_label(is_selected, label).clicked() {
            work.layer.clone_from(&layer.place);
            *work.selected = None;
        }
        ui.weak(layer.pieces.len().to_string());
    }

    /// Draws the line of a piece, and gives it when it is under the mouse.
    fn show_piece(&mut self, ui: &mut Ui, piece: &ScreenPiece, is_visible: bool) -> Option<ScreenPiece> {
        let Self {
            view,
            work,
            to_reveal,
        } = self;
        let line = ui.horizontal(|ui| {
            let icon = if is_visible { Icon::Seen } else { Icon::Hidden };
            if icon.bare(ui).clicked() {
                work.show_piece(piece, !is_visible);
            }
            let selected = work.selected.as_ref();
            let is_selected = selected.is_some_and(|selected| selected.piece == *piece);
            let mut label = RichText::new(piece_label(piece));
            if !is_visible {
                label = label.weak();
            }
            let label = ui.add(Button::selectable(is_selected, label).truncate());
            if to_reveal.as_ref() == Some(piece) {
                label.scroll_to_me(None);
            }
            if label.clicked() {
                *work.selected = Some(work.screen.select(work.draft, piece.clone()));
            }
            if label.double_clicked() {
                view.framed = Some(piece.clone());
            }
            label.hovered()
        });
        line.inner.then(|| piece.clone())
    }
}
