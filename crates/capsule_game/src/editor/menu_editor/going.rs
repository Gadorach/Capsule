//! The other screens: those the player goes to, those the player makes, and what leads from one to another.

use capsule_content::definition::common::{DefinitionId, LocalisedText};
use capsule_content::definition::contents::{AddedPiece, LayerPlace, LayerView, ScreenGoal, ScreenPreview};

use super::MenuEditor;
use crate::editor::contents_panels::ScreensRequest;
use crate::editor::new_pieces::{LayerKind, NewPiece, add_layer, free_name, new_choice};
use crate::editor::pieces::EditedScreen;
use crate::editor::screen_files::{EMPTY_SCREEN, NewScreen};
use crate::editor::{EditorError, EditorRequest, EditorView, NextScreen};

/// Places across the screen of the ways to other screens on a flat layer, those of a line coming one after the other.
const ENTRIES_ACROSS: [f32; 3] = [320.0, 120.0, 520.0];
/// Height of the lowest line of them, and how much higher each other one is.
const LOWEST_ENTRY: f32 = -428.0;
const ENTRY_STEP: f32 = 30.0;

impl MenuEditor {
    /// Does what the player asks the list of the screens.
    pub(super) fn go(&mut self, asked: ScreensRequest, view: &EditorView) -> Option<EditorRequest> {
        match asked {
            ScreensRequest::Open(screen) => self.show_screen(&screen),
            ScreensRequest::New(name) => {
                let base = DefinitionId::try_from(EMPTY_SCREEN.to_owned()).ok()?;
                let layer = Some(view.texts.interface("layer").to_owned());
                self.make_screen(NewScreen { name, base, layer }, view)
            }
            ScreensRequest::Copy(name) => {
                let base = view.edited_screen()?.id.clone();
                let layer = None;
                self.make_screen(NewScreen { name, base, layer }, view)
            }
        }
    }

    /// Goes to a screen that the game knows, which goes on so that what it shows comes.
    fn show_screen(&mut self, screen: &DefinitionId) -> Option<EditorRequest> {
        self.is_running = true;
        let preview = &self.things.screen(screen)?.preview;
        match NextScreen::new(screen.clone(), preview) {
            Ok(next) => Some(EditorRequest::Show(next)),
            Err(error) => {
                self.tell(Err(error));
                None
            }
        }
    }

    /// Makes a screen in the mod of the player and goes there, everything that has changed being written first.
    fn make_screen(&mut self, new: NewScreen, view: &EditorView) -> Option<EditorRequest> {
        match self.write_screen(&new, view) {
            Ok(next) => {
                self.is_running = true;
                Some(EditorRequest::Show(next))
            }
            Err(error) => {
                self.tell(Err(error));
                None
            }
        }
    }

    fn write_screen(&mut self, new: &NewScreen, view: &EditorView) -> Result<NextScreen, EditorError> {
        let library = view.session.library();
        let owner = view.receiver;
        let made = new.add(library, owner)?;
        self.draft.changes.retouches.copy(&new.base, &made);
        self.draft.changes.musics.copy(&new.base, &made);
        self.write(library, view.folders, owner)?;
        let preview = self.things.screen(&new.base).map(|screen| &screen.preview);
        Ok(NextScreen {
            ahead: Some(owner.id().clone()),
            ..NextScreen::new(made, preview.unwrap_or(&ScreenPreview::default()))?
        })
    }

    /// Adds what leads to the screen that is there to another one, where the player goes to put it.
    pub(super) fn lead_from(&mut self, from: &DefinitionId, view: &EditorView) -> Option<EditorRequest> {
        let library = view.session.library();
        let there = view.edited_screen()?.id;
        let known = self.things.screen(there)?;
        let words = match library.screens.get(there).map(|screen| &screen.name) {
            Some(name) if !name.0.is_empty() => name.clone(),
            _ => LocalisedText([(library.languages.first()?.clone(), known.label.clone())].into()),
        };
        let new = NewPiece::text(words, &known.label, &self.things)?;
        let goal = ScreenGoal::Open {
            screen: there.clone(),
            arguments: known.preview.arguments.clone(),
        };
        let menu = EditedScreen {
            id: from,
            told: library.screens.get(from).map(|screen| &screen.contents),
        };
        menu.change_contents(&mut self.draft, |contents| {
            let flat = contents
                .layers
                .iter()
                .find(|(_, layer)| layer.view == LayerView::Flat);
            let flat = flat.map(|(name, _)| LayerPlace::Added(name.clone()));
            let layer =
                flat.unwrap_or_else(|| add_layer(contents, LayerKind::Flat, view.texts.interface("layer")));
            let name = free_name(&new.stem, |name| {
                contents.pieces.contains_key(name) || contents.choices.contains_key(name)
            });
            let choice = new_choice(contents, &name, goal);
            let last = contents
                .pieces
                .values()
                .filter(|piece| piece.layer == layer)
                .count();
            let piece = AddedPiece {
                place: Some(entry_place(last)),
                ..AddedPiece::new(layer, new.shows)
            };
            contents.pieces.insert(name.clone(), piece);
            contents.choices.insert(name.clone(), choice);
            self.arriving.push(name);
        });
        self.show_screen(from)
    }
}

fn entry_place(rank: usize) -> [f32; 3] {
    let count = ENTRIES_ACROSS.len();
    let height = LOWEST_ENTRY + (rank / count) as f32 * ENTRY_STEP;
    [ENTRIES_ACROSS[rank % count], height, 0.0]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ways_to_other_screens_are_beside_one_another_then_higher() {
        assert_eq!(entry_place(0), [320.0, -428.0, 0.0]);
        assert_eq!(entry_place(1), [120.0, -428.0, 0.0]);
        assert_eq!(entry_place(3), [320.0, -398.0, 0.0]);
    }
}
