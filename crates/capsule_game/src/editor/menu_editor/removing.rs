//! What the player takes away from the screen, and the copies of what is there.

use capsule_content::definition::contents::{AddedPiece, LayerPlace};
use capsule_model::skeleton::Joint;

use super::MenuEditor;
use crate::editor::EditorView;
use crate::editor::new_pieces::{NewPiece, forget_choices, free_name};
use crate::editor::pieces::let_go;
use crate::screen::ScreenPiece;

impl MenuEditor {
    /// Makes a copy of the selected piece, which has nothing of the movements that a script gives.
    pub(super) fn duplicate(&mut self, view: &EditorView) {
        let Some((screen, selected)) = view.edited_screen().zip(self.selected.clone()) else {
            return;
        };
        let contents = screen.contents(&self.draft);
        let copy = match &selected.piece {
            ScreenPiece::Added(name) => contents
                .pieces
                .get(name)
                .map(|piece| (name.clone(), piece.clone())),
            ScreenPiece::OfFile(name) => self.world.find(&selected.piece).map(|(layer, piece)| {
                let new = NewPiece::piece(name.file.clone(), name.piece);
                let (size, turn, place) = piece.root.to_scale_rotation_translation();
                let turn = Joint::angles(turn).map(f32::to_degrees);
                let copy = AddedPiece {
                    place: Some(place.into()),
                    turn: Some(turn.into()),
                    size: Some(size.into()),
                    ..AddedPiece::new(layer.place.clone(), new.shows)
                };
                (new.stem, copy)
            }),
        };
        drop(contents);
        if let Some((stem, copy)) = copy {
            screen.change_contents(&mut self.draft, |contents| {
                let name = free_name(&stem, |name| contents.pieces.contains_key(name));
                contents.pieces.insert(name.clone(), copy);
                self.arriving.push(name);
            });
        }
    }

    /// Takes the selected piece or the selected layer away, a piece of the script being only hidden.
    pub(super) fn remove(&mut self, view: &EditorView) {
        let Some(screen) = view.edited_screen() else {
            return;
        };
        let world = &self.world;
        let seen = |name: &str| {
            world
                .root(&ScreenPiece::Added(name.to_owned()))
                .translation
                .into()
        };
        if let Some(LayerPlace::Added(layer)) = &self.layer {
            let layer = layer.clone();
            screen.change_contents(&mut self.draft, |contents| {
                contents.layers.remove(&layer);
                let gone = LayerPlace::Added(layer);
                let_go(contents, |_, piece| piece.layer == gone, &seen);
                contents.pieces.retain(|_, piece| piece.layer != gone);
                forget_choices(contents);
            });
            self.layer = None;
            return;
        }
        let Some(selected) = self.selected.take() else {
            return;
        };
        match &selected.piece {
            ScreenPiece::Added(name) => screen.change_contents(&mut self.draft, |contents| {
                let_go(contents, |other, _| other == name, &seen);
                contents.pieces.remove(name);
                forget_choices(contents);
            }),
            piece @ ScreenPiece::OfFile(_) => {
                let root = self.world.root(piece);
                if let Some(before) = screen.values(&self.draft, piece, &root) {
                    let mut after = before;
                    after.is_visible = false;
                    screen.change(&mut self.draft, &selected, [&before, &after]);
                }
                self.selected = Some(selected);
            }
        }
    }
}
