//! What the player adds to the screen.

use std::path::PathBuf;

use capsule_content::asset::AssetReference;
use capsule_content::definition::common::LocalisedText;
use capsule_content::definition::contents::{AddedPiece, LayerPlace, LayerView, ShownThing};
use capsule_model::scene::SceneFile;
use capsule_modelling::transform::TransformStep;

use super::MenuEditor;
use crate::added_files::AddedFile;
use crate::editor::contents_panels::AddRequest;
use crate::editor::new_pieces::{LayerKind, NewPiece, add_layer, arrival, free_name};
use crate::editor::pieces::EditedScreen;
use crate::editor::{EditorError, EditorQuestion, EditorRequest, EditorView};
use crate::screen::ScreenPiece;

/// A file of the computer that the player adds to the screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileToAdd {
    /// A picture.
    Picture(PathBuf),
    /// A model.
    Model(PathBuf),
}

impl MenuEditor {
    /// Adds something to the screen, or asks for its file.
    pub(super) fn add(&mut self, asked: AddRequest, view: &EditorView) -> Option<EditorRequest> {
        let library = view.session.library();
        let new = match asked {
            AddRequest::Picture => return Some(EditorRequest::Ask(EditorQuestion::AddPicture)),
            AddRequest::Model => return Some(EditorRequest::Ask(EditorQuestion::AddModel)),
            AddRequest::Layer => {
                let screen = view.edited_screen()?;
                let mut place = None;
                screen.change_contents(&mut self.draft, |contents| {
                    place = Some(add_layer(
                        contents,
                        LayerKind::Flat,
                        view.texts.interface("layer"),
                    ));
                });
                (self.layer, self.selected) = (place, None);
                return None;
            }
            AddRequest::Text => {
                let word = view.texts.interface("text");
                let words = library
                    .languages
                    .first()
                    .map(|language| (language.clone(), word.to_owned()));
                NewPiece::text(LocalisedText(words.into_iter().collect()), word, &self.things)
            }
            AddRequest::Borg => NewPiece::borg(library, &self.things),
            AddRequest::Piece(file) => Some(NewPiece::piece(file, 0)),
        };
        self.add_piece(new?, view);
        None
    }

    /// Adds the file the player has chosen since the last picture.
    pub(super) fn add_file(&mut self, view: &EditorView) {
        let Some(file) = self.file_to_add.take() else {
            return;
        };
        match self.pieces_of(&file, view) {
            Ok(pieces) => pieces.into_iter().for_each(|piece| self.add_piece(piece, view)),
            Err(error) => self.tell(Err(error)),
        }
    }

    /// Puts a file of the player in the mod, and gives the pieces that show what it has.
    fn pieces_of(&self, file: &FileToAdd, view: &EditorView) -> Result<Vec<NewPiece>, EditorError> {
        let library = view.session.library();
        match file {
            FileToAdd::Picture(path) => {
                let name = AddedFile::picture(path, self.longest_side, view.receiver, library)?.name;
                Ok(vec![NewPiece::picture(AssetReference::whole(name))])
            }
            FileToAdd::Model(path) => {
                let name = AddedFile::model(path, view.receiver, library)?.name;
                let asset = AssetReference::whole(name);
                let scene: SceneFile = library.model(&asset).map_err(EditorError::Model)?;
                let pieces = (0..scene.pieces.len()).map(|piece| NewPiece::piece(asset.clone(), piece));
                Ok(pieces.collect())
            }
        }
    }

    /// Adds a piece, which is selected and put where the player sees it once it is there.
    fn add_piece(&mut self, new: NewPiece, view: &EditorView) {
        let Some(screen) = view.edited_screen() else {
            return;
        };
        let place = self.layer_for(&new, &screen);
        screen.change_contents(&mut self.draft, |contents| {
            let place =
                place.unwrap_or_else(|| add_layer(contents, new.layer, view.texts.interface("layer")));
            let name = free_name(&new.stem, |name| contents.pieces.contains_key(name));
            contents
                .pieces
                .insert(name.clone(), AddedPiece::new(place, new.shows));
            self.arriving.push(name);
        });
    }

    /// The layer something new goes on, or nothing when it needs a new one.
    fn layer_for(&self, new: &NewPiece, screen: &EditedScreen) -> Option<LayerPlace> {
        let chosen = self
            .selected
            .as_ref()
            .and_then(|selected| self.world.find(&selected.piece));
        let chosen = self.layer.clone().or_else(|| Some(chosen?.0.place.clone()));
        if let Some(chosen) = chosen {
            return Some(chosen);
        }
        let layers = || self.world.layers.iter().rev();
        let place = match new.layer {
            LayerKind::Flat => {
                let contents = screen.contents(&self.draft);
                let mut layers = contents.layers.iter().rev();
                let flat = layers.find(|(_, layer)| layer.view == LayerView::Flat);
                return flat.map(|(name, _)| LayerPlace::Added(name.clone()));
            }
            LayerKind::Deep => layers().find(|layer| layer.eye().is_some()),
            LayerKind::Any => {
                // What is with the others of its file is lit and seen as they are.
                let is_beside = |piece: &ScreenPiece| match (&new.shows, piece.of_file()) {
                    (ShownThing::Piece(new), Some(piece)) => new.scene.is_file_of(&piece.file),
                    _ => false,
                };
                let beside = layers().find(|layer| layer.pieces.iter().any(|piece| is_beside(&piece.piece)));
                beside.or_else(|| layers().next())
            }
        };
        place.map(|layer| layer.place.clone())
    }

    /// Selects what has just come, and puts it where the player sees it.
    pub(super) fn welcome(&mut self, view: &EditorView) {
        let Some(screen) = view.edited_screen() else {
            return;
        };
        let is_there = |name: &String| screen.contents(&self.draft).pieces.contains_key(name);
        if self.arriving.is_empty() || !self.arriving.iter().all(is_there) {
            return;
        }
        let arriving = std::mem::take(&mut self.arriving).into_iter();
        let arriving: Vec<_> = arriving.map(ScreenPiece::Added).collect();
        let found: Vec<_> = arriving
            .iter()
            .filter_map(|piece| self.world.find(piece))
            .collect();
        let pieces: Vec<_> = found.iter().map(|(_, piece)| *piece).collect();
        let step = found
            .first()
            .and_then(|(layer, _)| Some((layer, arrival(layer, &pieces)?)));
        if let Some((layer, step)) = step {
            for piece in pieces {
                let selected = screen.select(&self.draft, piece.piece.clone());
                let Some(before) = screen.values(&self.draft, &selected.piece, &piece.root) else {
                    continue;
                };
                let own = TransformStep {
                    translation: step.matrix().transform_point3(piece.pivot) - piece.pivot,
                    ..step
                };
                let after = before.moved(&own, &layer.space);
                screen.change(&mut self.draft, &selected, [&before, &after]);
            }
        }
        let last = arriving.into_iter().next_back();
        (self.layer, self.selected) = (None, last.map(|piece| screen.select(&self.draft, piece)));
    }
}
