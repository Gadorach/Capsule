use std::borrow::Cow;

use capsule_content::definition::common::DefinitionId;
use capsule_content::definition::contents::ScreenContents;
use glam::Affine3A;

use super::{PieceValues, SelectedPiece};
use crate::editor::EditDraft;
use crate::screen::{Scope, ScreenPiece};

/// The screen that is edited.
#[derive(Debug, Clone, Copy)]
pub struct EditedScreen<'a> {
    /// Its name.
    pub id: &'a DefinitionId,
    /// What it has besides its script before any change, if anything.
    pub told: Option<&'a ScreenContents>,
}

impl<'a> EditedScreen<'a> {
    /// What the screen has besides its script, once changed.
    pub fn contents(&self, draft: &'a EditDraft) -> Cow<'a, ScreenContents> {
        let changed = draft.changes.contents.get(self.id).map(AsRef::as_ref);
        changed.or(self.told).map_or_else(Cow::default, Cow::Borrowed)
    }
}

impl EditedScreen<'_> {
    /// Changes what the screen has besides its script.
    pub fn change_contents(&self, draft: &mut EditDraft, change: impl FnOnce(&mut ScreenContents)) {
        let mut contents = self.contents(draft).into_owned();
        change(&mut contents);
        draft.changes.contents.set(self.id.clone(), contents);
    }

    /// Where what changes in a piece counts.
    pub fn select(&self, draft: &EditDraft, piece: ScreenPiece) -> SelectedPiece {
        let scope = piece
            .of_file()
            .map(|name| draft.changes.retouches.scope(self.id, name));
        SelectedPiece {
            scope: scope.unwrap_or(Scope::Screen),
            piece,
        }
    }

    /// What the player changes in a piece, `root` being where its first joint is in its layer.
    pub fn values(&self, draft: &EditDraft, piece: &ScreenPiece, root: &Affine3A) -> Option<PieceValues> {
        match piece {
            ScreenPiece::OfFile(name) => {
                let retouch = draft.changes.retouches.on(self.id, &name.file, name.piece);
                Some(PieceValues::of_retouch(&retouch))
            }
            ScreenPiece::Added(name) => {
                let contents = self.contents(draft);
                let piece = contents.pieces.get(name)?;
                Some(PieceValues::of_added(piece, root))
            }
        }
    }

    /// Changes what the player sees of a piece, from some values to others.
    pub fn change(&self, draft: &mut EditDraft, selected: &SelectedPiece, values: [&PieceValues; 2]) {
        let [before, after] = values;
        match &selected.piece {
            ScreenPiece::OfFile(name) => {
                let retouches = &mut draft.changes.retouches;
                retouches.change(name, self.id, selected.scope, after.retouch());
            }
            ScreenPiece::Added(name) => self.change_contents(draft, |contents| {
                if let Some(piece) = contents.pieces.get_mut(name) {
                    after.write(before, piece);
                }
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use capsule_content::asset::AssetReference;
    use capsule_content::definition::contents::{AddedPiece, LayerPlace, ShownThing};
    use glam::Vec3;

    use super::*;
    use crate::screen::PieceName;

    #[test]
    fn a_piece_is_changed_where_it_is_told() {
        let id: DefinitionId = "title".parse().expect("a name");
        let screen = EditedScreen { id: &id, told: None };
        let file = AssetReference::whole("title.arc".to_owned().try_into().expect("a name"));
        let mut draft = EditDraft::default();
        screen.change_contents(&mut draft, |contents| {
            let shows = ShownThing::Picture(file.clone());
            let piece = AddedPiece::new(LayerPlace::OfScript(0), shows);
            contents.pieces.insert("photo".to_owned(), piece);
        });
        let root = Affine3A::from_translation(Vec3::Y);
        for piece in [
            ScreenPiece::OfFile(PieceName::new(&file, 2)),
            ScreenPiece::Added("photo".to_owned()),
        ] {
            let selected = screen.select(&draft, piece);
            let before = screen.values(&draft, &selected.piece, &root).expect("values");
            let after = PieceValues {
                place: Vec3::X,
                opacity: 0.5,
                ..before
            };
            screen.change(&mut draft, &selected, [&before, &after]);
            assert_eq!(screen.values(&draft, &selected.piece, &root), Some(after));
        }
        assert_eq!(draft.changes.retouches.on(&id, &file, 2).opacity, 0.5);
        assert_eq!(
            screen.contents(&draft).pieces["photo"].place,
            Some([1.0, 0.0, 0.0])
        );
        assert_eq!(
            screen.values(&draft, &ScreenPiece::Added("other".to_owned()), &root),
            None
        );
    }
}
