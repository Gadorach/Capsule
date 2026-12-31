use egui::{CollapsingHeader, DragValue, Grid, RichText, ScrollArea, Ui};
use glam::{Affine3A, Vec3};

use super::EditDraft;
use super::pieces::{EditedScreen, PieceValues, SelectedPiece, piece_label};
use crate::interface::InterfaceTexts;
use crate::screen::{Scope, ScreenPiece, SeenPiece};

/// Names of the three axes, before their values.
const AXES: [&str; 3] = ["X ", "Y ", "Z "];
/// Share of the picture that a value goes through for each point of the mouse.
const PLACE_SHARE: f32 = 1.0 / 800.0;
/// Degrees that a value changes by for each point of the mouse.
const TURN_SPEED: f32 = 0.5;
const SIZE_SPEED: f32 = 0.005;
const LEAST_SIZE: f32 = 0.01;
const GREATEST_SIZE: f32 = 100.0;
const OPACITY_SPEED: f32 = 0.005;
const LIST_HEIGHT: f32 = 160.0;
/// Decimals of what is written.
const DECIMALS: usize = 2;
const SIZE_SIGN: &str = "\u{d7} ";
const DEGREES: &str = "\u{b0}";

/// The pieces of a screen, and what changes in one of them.
#[derive(Debug, Clone, Copy)]
pub struct PiecePanel<'a> {
    /// The texts.
    pub texts: &'a InterfaceTexts,
    /// The screen.
    pub screen: EditedScreen<'a>,
    /// The pieces, from the first one drawn to the last one.
    pub pieces: &'a [SeenPiece],
}

impl PiecePanel<'_> {
    /// Draws what changes in the selected piece, `root` being where its first joint is in its layer.
    pub fn show(&self, ui: &mut Ui, selected: &mut SelectedPiece, draft: &mut EditDraft, root: &Affine3A) {
        let Some(before) = self.screen.values(draft, &selected.piece, root) else {
            return;
        };
        let scope = selected.scope;
        let mut values = before;
        ui.label(RichText::new(piece_label(&selected.piece)).strong());
        Grid::new("piece values")
            .num_columns(2)
            .show(ui, |ui| self.show_values(ui, &selected.piece, &mut values));
        ui.horizontal(|ui| {
            ui.checkbox(&mut values.is_visible, self.texts.interface("visible"));
            if matches!(selected.piece, ScreenPiece::Added(_)) {
                return;
            }
            let mut is_everywhere = selected.scope == Scope::EveryScreen;
            ui.checkbox(&mut is_everywhere, self.texts.interface("every_screen"));
            selected.scope = if is_everywhere {
                Scope::EveryScreen
            } else {
                Scope::Screen
            };
            if ui.button(self.texts.interface("restore")).clicked() {
                values = PieceValues::NONE;
            }
        });
        if (selected.scope, values) != (scope, before) {
            self.screen.change(draft, selected, [&before, &values]);
        }
    }

    fn show_values(&self, ui: &mut Ui, piece: &ScreenPiece, values: &mut PieceValues) {
        let row = |ui: &mut Ui, title: &str, add: &mut dyn FnMut(&mut Ui)| {
            ui.label(self.texts.interface(title));
            ui.horizontal(add);
            ui.end_row();
        };
        let speed = self.speed(piece);
        row(ui, "position", &mut |ui| {
            for (value, axis) in values.place.as_mut().iter_mut().zip(AXES) {
                ui.add(
                    DragValue::new(value)
                        .speed(speed)
                        .prefix(axis)
                        .max_decimals(DECIMALS),
                );
            }
        });
        row(ui, "rotation", &mut |ui| {
            for (value, axis) in values.turn.as_mut().iter_mut().zip(AXES) {
                let value = DragValue::new(value).speed(TURN_SPEED).max_decimals(DECIMALS);
                ui.add(value.prefix(axis).suffix(DEGREES));
            }
        });
        row(ui, "size", &mut |ui| {
            let before = values.size.max_element();
            let mut size = before;
            let sizes = LEAST_SIZE..=GREATEST_SIZE;
            let whole = DragValue::new(&mut size)
                .speed(SIZE_SPEED)
                .range(sizes)
                .prefix(SIZE_SIGN);
            if ui.add(whole).changed() {
                let is_even = values.size == Vec3::splat(before);
                values.size = if is_even {
                    Vec3::splat(size)
                } else {
                    values.size * size / before
                };
            }
        });
        row(ui, "stretch", &mut |ui| {
            for (value, axis) in values.size.as_mut().iter_mut().zip(AXES) {
                ui.add(
                    DragValue::new(value)
                        .speed(SIZE_SPEED)
                        .prefix(axis)
                        .max_decimals(DECIMALS),
                );
            }
        });
        row(ui, "colour", &mut |ui| {
            ui.color_edit_button_rgb(&mut values.colour);
        });
        row(ui, "opacity", &mut |ui| {
            let opacity = DragValue::new(&mut values.opacity).speed(OPACITY_SPEED);
            ui.add(opacity.range(0.0..=1.0).max_decimals(DECIMALS));
        });
    }

    /// Draws the list of the pieces, those that are hidden coming last, and gives the one under the mouse.
    pub fn list(
        &self,
        ui: &mut Ui,
        selected: &mut Option<ScreenPiece>,
        draft: &EditDraft,
    ) -> Option<ScreenPiece> {
        let mut pointed = None;
        let title = format!("{} ({})", self.texts.interface("pieces"), self.pieces.len());
        CollapsingHeader::new(title).id_salt("pieces").show(ui, |ui| {
            let hidden = draft.changes.retouches.hidden_on(self.screen.id);
            let hidden = hidden.map(|name| (ScreenPiece::from(name.clone()), true));
            // The last one drawn is over the others.
            let shown = self.pieces.iter().rev().map(|piece| (piece.piece.clone(), false));
            ScrollArea::vertical().max_height(LIST_HEIGHT).show(ui, |ui| {
                ui.set_width(ui.available_width());
                for (piece, is_hidden) in shown.chain(hidden) {
                    let mut label = RichText::new(piece_label(&piece));
                    if is_hidden {
                        label = label.weak().strikethrough();
                    }
                    let line = ui.selectable_label(selected.as_ref() == Some(&piece), label);
                    if line.hovered() {
                        pointed = Some(piece.clone());
                    }
                    if line.clicked() {
                        *selected = Some(piece);
                    }
                }
            });
        });
        pointed
    }

    /// Units a value changes by for each point of the mouse.
    fn speed(&self, piece: &ScreenPiece) -> f32 {
        let seen = self.pieces.iter().find(|seen| seen.piece == *piece);
        let across = seen.map(|seen| seen.strides[0].length());
        across
            .filter(|across| *across > 0.0)
            .map_or(1.0, |across| across * PLACE_SHARE)
    }
}
