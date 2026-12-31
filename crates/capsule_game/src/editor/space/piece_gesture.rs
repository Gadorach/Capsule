use capsule_modelling::transform::{GestureKind, GestureView, TransformGesture, TransformStep};
use egui::Ui;
use glam::{Affine3A, Quat, Vec2, Vec3};

use super::Handle;
use crate::editor::EditDraft;
use crate::editor::pieces::{EditedScreen, PieceValues, SelectedPiece};
use crate::free_view::{GestureInput, gesture_values};
use crate::interface::InterfaceTexts;
use crate::screen::LayerSpace;

/// A piece that goes with the mouse.
#[derive(Debug, Clone)]
pub struct PieceGesture {
    /// How it goes.
    pub gesture: TransformGesture,
    selected: SelectedPiece,
    /// What there was before it, which comes back when the gesture is left.
    before: EditDraft,
    values: PieceValues,
    space: LayerSpace,
    /// What the button of the mouse holds, which it drops once it is up, or nothing when a key has started it.
    pub handle: Option<Handle>,
}

/// What becomes of a gesture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GestureEnd {
    /// The piece stays where it is.
    Done,
    /// The piece is back where it was.
    Left,
}

/// The piece that a gesture takes, where it is.
#[derive(Debug, Clone, Copy)]
pub struct TakenPiece<'a> {
    /// Which one it is.
    pub selected: &'a SelectedPiece,
    /// The space of its layer.
    pub space: LayerSpace,
    /// Its first joint, in its layer.
    pub root: Affine3A,
    /// Where it is in the world.
    pub pivot: Vec3,
    /// What the player has changed in it.
    pub values: PieceValues,
}

impl TakenPiece<'_> {
    /// The axes it moves, turns or changes size along, in the world.
    ///
    /// It has its own size along its own axes, and its place along those of its layer.
    pub fn axes(&self, kind: GestureKind) -> Quat {
        let layer = self.space.rotation();
        match kind {
            GestureKind::Scale => layer * turn_of(&self.root),
            GestureKind::Move | GestureKind::Turn => layer,
        }
    }
}

/// The turn of a place, whatever its size is.
fn turn_of(place: &Affine3A) -> Quat {
    let (_, turn, _) = place.to_scale_rotation_translation();
    turn.normalize()
}

impl PieceGesture {
    /// Takes a piece from where the mouse is, by one of its handles or with a key when the button of the mouse does not
    /// hold it.
    pub fn new(
        kind: GestureKind,
        taken: &TakenPiece,
        draft: &EditDraft,
        mouse: Vec2,
        handle: Option<Handle>,
    ) -> Self {
        let mut gesture = TransformGesture::new(kind, taken.pivot, mouse);
        gesture.axes = taken.axes(kind);
        if let Some(handle) = handle {
            gesture.constraint = handle.constraint();
        }
        Self {
            gesture,
            selected: taken.selected.clone(),
            before: draft.clone(),
            values: taken.values,
            space: taken.space,
            handle,
        }
    }

    /// Makes the piece go where the mouse and the keys tell, and gives what becomes of the gesture once it is over.
    pub fn follow(
        &mut self,
        ui: &Ui,
        view: &GestureView,
        screen: &EditedScreen,
        draft: &mut EditDraft,
    ) -> Option<GestureEnd> {
        let is_exact = ui.input(|input| input.modifiers.shift);
        let is_released = ui.input(|input| !input.pointer.primary_down());
        let input = GestureInput::take(ui, &mut self.gesture.number);
        for constraint in input.constraints {
            self.gesture.constrain(constraint);
        }
        if input.is_left {
            *draft = self.before.clone();
            return Some(GestureEnd::Left);
        }
        self.gesture.follow(view, is_exact);
        let step = self.gesture.step(view);
        self.apply(&step, screen, draft);
        let is_done = input.is_done || (self.handle.is_some() && is_released);
        is_done.then_some(GestureEnd::Done)
    }

    /// Puts the piece where a step brings it from where it was.
    fn apply(&self, step: &TransformStep, screen: &EditedScreen, draft: &mut EditDraft) {
        *draft = self.before.clone();
        if !step.is_still() {
            let moved = self.values.moved(step, &self.space);
            screen.change(draft, &self.selected, [&self.values, &moved]);
        }
    }

    /// What it does and its values, as the player reads them.
    pub fn text(&self, view: &GestureView, texts: &InterfaceTexts) -> String {
        let title = match self.gesture.kind {
            GestureKind::Move => "move",
            GestureKind::Turn => "turn",
            GestureKind::Scale => "resize",
        };
        let values = gesture_values(
            &self.gesture,
            &GestureView {
                snaps: false,
                ..*view
            },
        );
        let parts = [texts.interface(title).to_owned()].into_iter().chain(values);
        parts.collect::<Vec<_>>().join("   ")
    }
}
