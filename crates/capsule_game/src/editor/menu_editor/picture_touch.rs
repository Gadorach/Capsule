//! What the mouse does to the pieces on the picture of the player.

use capsule_modelling::transform::GestureView;
use capsule_modelling::view::ViewSpace;
use egui::{Rect, Ui};
use glam::Vec2;

use super::MenuEditor;
use crate::editor::pieces::EditedScreen;
use crate::editor::space::{PieceGesture, PieceHandles, TakenPiece};
use crate::editor::{CanvasTouch, EditorView, PictureCanvas};
use crate::free_view::{ViewText, gesture_step, show_view_text};
use crate::screen::{PieceGrip, SeenPiece};

impl MenuEditor {
    /// Follows the mouse on the picture.
    pub(super) fn touch(&mut self, ui: &Ui, view: &EditorView, pieces: &[SeenPiece]) {
        let Some(screen) = view.edited_screen() else {
            return;
        };
        let picture = view.picture(ui.ctx().pixels_per_point());
        let selected = self.selected.as_ref().map(|selected| &selected.piece);
        let grip = pieces.iter().find(|piece| Some(&piece.piece) == selected);
        let grip = grip.and_then(|piece| piece.grip);
        let seen = grip.map(|grip| gesture_view(ui, picture, &grip));
        let taken = grip.and_then(|grip| self.taken(&grip, &screen));
        let handles = taken.zip(seen).and_then(|(taken, seen)| {
            PieceHandles::new(self.tool, taken.pivot, taken.axes(self.tool), &seen.space)
        });
        let canvas = PictureCanvas {
            picture,
            pieces,
            pointed: self.pointed.as_ref(),
            handles: handles.as_ref(),
            held: self.gesture.as_ref().and_then(|gesture| gesture.handle),
        };
        let mut piece = selected.cloned();
        let touch = canvas.show(ui, &mut piece);
        if self.gesture.is_some() {
            self.follow_gesture(ui, view, picture, seen.as_ref(), &screen);
            return;
        }
        if let Some(CanvasTouch::Taken(handle, place)) = touch {
            self.gesture = taken.map(|taken| {
                let mouse = Vec2::new(place.x, place.y);
                PieceGesture::new(self.tool, &taken, &self.draft, mouse, Some(handle))
            });
            return;
        }
        self.take(piece, &screen);
        if let Some((CanvasTouch::Moved(moved), selected)) = touch.zip(self.selected.as_ref()) {
            let root = self.world.root(&selected.piece);
            if let Some(before) = screen.values(&self.draft, &selected.piece, &root) {
                let mut after = before;
                after.place += moved;
                screen.change(&mut self.draft, selected, [&before, &after]);
            }
        }
    }

    /// Makes the selected piece go on with the mouse, which leaves it when it is not seen any more.
    fn follow_gesture(
        &mut self,
        ui: &Ui,
        view: &EditorView,
        picture: Rect,
        seen: Option<&GestureView>,
        screen: &EditedScreen,
    ) {
        let Some((mut gesture, seen)) = self.gesture.take().zip(seen) else {
            return;
        };
        let end = gesture.follow(ui, seen, screen, &mut self.draft);
        show_view_text(ui, picture, ViewText::Status(&gesture.text(seen, view.texts)));
        self.gesture = end.is_none().then_some(gesture);
    }

    /// The selected piece, where it is.
    fn taken(&self, grip: &PieceGrip, screen: &EditedScreen) -> Option<TakenPiece<'_>> {
        let selected = self.selected.as_ref()?;
        Some(TakenPiece {
            selected,
            space: grip.space,
            root: grip.root,
            pivot: grip.pivot,
            values: screen.values(&self.draft, &selected.piece, &grip.root)?,
        })
    }
}

/// What the mouse does around a piece, as the player sees it.
fn gesture_view(ui: &Ui, picture: Rect, grip: &PieceGrip) -> GestureView {
    let [corner, size] = [picture.min.to_vec2(), picture.size()].map(|place| Vec2::new(place.x, place.y));
    let space = ViewSpace::new(grip.projection, corner, size);
    let (mouse, snaps) = ui.input(|input| (input.pointer.latest_pos(), input.modifiers.command));
    let mouse = mouse.unwrap_or_else(|| picture.center());
    GestureView {
        space,
        forward: grip.forward,
        mouse: Vec2::new(mouse.x, mouse.y),
        snaps,
        step: gesture_step(space.point_length(grip.pivot) * size.y),
    }
}
