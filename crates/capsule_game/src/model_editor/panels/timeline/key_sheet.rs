use capsule_modelling::movement::KeySelection;
use capsule_modelling::outline::OutlineNode;
use capsule_modelling::session::EditOperation;
use egui::scroll_area::ScrollSource;
use egui::{
    Key, Modifiers, PointerButton, Pos2, Rect, Response, ScrollArea, Sense, Stroke, Ui, UiBuilder, Vec2,
    pos2, vec2,
};

use super::key_mark::KeyMark;
use super::key_move::KeyMove;
use super::key_row::KeyRow;
use super::row_name::RowName;
use super::sheet_colours::{BACKGROUND, CHOSEN, HEAD, OUTSIDE, STRIPE};
use super::sheet_ruler::{RULER_HEIGHT, draw_ruler};
use super::sheet_scale::SheetScale;
use super::sheet_span::SheetSpan;
use super::sheet_view::SheetView;
use crate::interface::InterfaceTexts;
use crate::model_editor::opened::OpenedModel;
use crate::model_editor::panels::NodeLabels;
use crate::model_editor::work::{WorkCommand, WorkMenu, asked_key_command};
use crate::panel_look::shown_colour;

const ROW_HEIGHT: f32 = 18.0;
const NAMES_WIDTH: f32 = 170.0;
/// Largest share of the width the names have.
const NAMES_SHARE: f32 = 0.35;
/// Space on each side of the frames, so that the first and the last one are whole.
const MARGIN: f32 = 12.0;
const HEAD_WIDTH: f32 = 2.0;
const HEAD_SIZE: f32 = 5.0;
/// Opacity of the inside of the rectangle that selects.
const AREA_OPACITY: f32 = 0.15;

/// The keys of the movement that is played, line by line.
#[derive(Debug, Clone, Default)]
pub(super) struct KeySheet {
    /// The movement it shows.
    movement: Option<usize>,
    /// The frames that are seen, or nothing for the whole movement.
    span: Option<SheetSpan>,
    /// How the chosen keys follow the mouse.
    moved: Option<KeyMove>,
    /// Where the rectangle that selects keys starts.
    area: Option<Pos2>,
}

impl KeySheet {
    /// Whether keys follow the mouse.
    pub(super) const fn is_busy(&self) -> bool {
        self.moved.is_some()
    }

    /// Stops what is being done without keeping it, and tells whether something was.
    pub(super) fn cancel(&mut self, opened: &mut OpenedModel) -> bool {
        if self.moved.take().is_some() {
            opened.session.abandon();
            return true;
        }
        self.area.take().is_some()
    }

    /// Draws the keys, and follows what the player does to them.
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        texts: &InterfaceTexts,
        opened: &mut OpenedModel,
    ) -> Option<WorkCommand> {
        let (position, movement) = opened.session.state().played()?;
        if self.movement != Some(position) {
            *self = Self {
                movement: Some(position),
                ..Self::default()
            };
        }
        let part = movement.owner.part();
        let selected = opened.session.state().nodes.key_owners(opened.document(), part);
        let rows = KeyRow::of(&movement.animation, &selected);
        let length = movement.animation.length;
        let rect = ui.available_rect_before_wrap();
        // The panel keeps the height it is given.
        ui.allocate_rect(rect, Sense::hover());
        let names = NAMES_WIDTH.min(rect.width() * NAMES_SHARE);
        let (_, frames) = rect.split_left_right_at_x(rect.left() + names);
        let scale = SheetScale {
            span: self.span.unwrap_or_else(|| SheetSpan::whole(length)),
            range: frames.shrink2(vec2(MARGIN, 0.0)).x_range(),
        };
        let painter = ui.painter_at(frames);
        painter.rect_filled(frames, 0.0, BACKGROUND);
        let (_, after) =
            frames.split_left_right_at_x(scale.place(length).clamp(frames.left(), frames.right()));
        painter.rect_filled(after, 0.0, OUTSIDE);
        // What the mouse does is followed under the names, which come after it.
        let response = ui.interact(frames, ui.scope_id().with("keys"), Sense::click_and_drag());
        let below = rect.with_min_y(rect.top() + RULER_HEIGHT);
        let view = SheetView {
            scale,
            rows: self.show_rows(ui, texts, opened, [below, frames], &scale, &rows),
        };
        draw_ruler(&painter, frames, &scale);
        let head = scale.place(opened.timeline.frame);
        let line = [pos2(head, frames.top()), pos2(head, frames.bottom())];
        painter.line_segment(line, Stroke::new(HEAD_WIDTH, HEAD));
        painter.circle_filled(pos2(head, frames.top() + RULER_HEIGHT / 2.0), HEAD_SIZE, HEAD);
        self.follow_span(ui, &response, &scale, length);
        self.follow(ui, &response, opened, &view, frames)
    }

    /// Draws the lines, and gives those that are seen.
    fn show_rows(
        &self,
        ui: &mut Ui,
        texts: &InterfaceTexts,
        opened: &mut OpenedModel,
        [below, frames]: [Rect; 2],
        scale: &SheetScale,
        rows: &[KeyRow],
    ) -> Vec<(KeyRow, egui::Rangef)> {
        let mut seen = Vec::new();
        let mut clicked = None;
        let state = opened.session.state();
        let Some((_, movement)) = state.played() else {
            return seen;
        };
        let part = movement.owner.part();
        let labels = NodeLabels {
            texts,
            document: opened.document(),
        };
        let mut inner = ui.new_child(UiBuilder::new().max_rect(below));
        inner.spacing_mut().item_spacing = Vec2::ZERO;
        let list = ScrollArea::vertical()
            .auto_shrink(false)
            .scroll_source(ScrollSource::MOUSE_WHEEL | ScrollSource::SCROLL_BAR);
        list.show_rows(&mut inner, ROW_HEIGHT, rows.len(), |ui, range| {
            for position in range {
                let row = rows[position];
                let size = vec2(ui.available_width(), ROW_HEIGHT);
                let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
                let clipped = ui.painter().with_clip_rect(ui.clip_rect().intersect(frames));
                if position % 2 == 0 {
                    let stripe = rect.with_min_x(frames.left());
                    ui.painter().rect_filled(stripe, 0.0, STRIPE);
                }
                let is_played = row.is_played(movement.motion.root);
                for (moment, mark) in KeyMark::of(row, &movement.animation, &state.keys) {
                    let place = pos2(scale.place(moment.0), rect.center().y);
                    let colour = mark.colour.and_then(|property| state.numbers(property, moment.0));
                    mark.draw(&clipped, place, is_played, colour.map(shown_colour));
                }
                let name = rect.with_max_x(frames.left());
                let response = ui.interact(name, ui.scope_id().with(("name", position)), Sense::click());
                if response.clicked() {
                    clicked = Some((row, ui.input(|input| input.modifiers.shift)));
                }
                let line = RowName {
                    labels,
                    part,
                    row,
                    is_played,
                    is_hovered: response.hovered(),
                };
                line.draw(ui, name);
                if !is_played {
                    response.on_hover_text(texts.interface("no_effect"));
                }
                seen.push((row, rect.y_range()));
            }
        });
        if let Some((row, is_added)) = clicked {
            match row.owner() {
                Some(owner) => {
                    if let Some(node) = OutlineNode::of_key_owner(owner, opened.document(), part) {
                        opened.select(Some(node), is_added);
                    }
                }
                None => opened.select(None, false),
            }
        }
        seen
    }

    /// Changes which frames are seen.
    fn follow_span(&mut self, ui: &Ui, response: &Response, scale: &SheetScale, length: f32) {
        let step = scale.step();
        if response.dragged_by(PointerButton::Middle) {
            self.span = Some(scale.span.moved(-response.drag_delta().x / step, length));
        }
        let Some(mouse) = response.hover_pos() else {
            return;
        };
        let (zoom, scroll) = ui.input(|input| (input.zoom_delta(), input.smooth_scroll_delta().x));
        if zoom != 1.0 {
            self.span = Some(scale.span.zoomed(zoom, scale.frame(mouse.x), length));
        } else if scroll != 0.0 {
            self.span = Some(scale.span.moved(-scroll / step, length));
        }
        if ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Home)) {
            self.span = None;
        }
    }

    /// Follows the mouse and the keys.
    fn follow(
        &mut self,
        ui: &Ui,
        response: &Response,
        opened: &mut OpenedModel,
        view: &SheetView,
        frames: Rect,
    ) -> Option<WorkCommand> {
        let mouse = ui.input(|input| input.pointer.latest_pos())?;
        let frame = view.scale.frame(mouse.x);
        if let Some(moved) = self.moved {
            self.follow_move(ui, moved, frame, opened);
            return None;
        }
        let (_, movement) = opened.session.state().played()?;
        let animation = &movement.animation;
        let modifiers = ui.input(|input| input.modifiers);
        let is_on_ruler = |place: Pos2| place.y < frames.top() + RULER_HEIGHT;
        let origin = ui.input(|input| input.pointer.press_origin());
        if response.is_pointer_button_down_on()
            && ui.input(|input| input.pointer.primary_down())
            && origin.is_some_and(is_on_ruler)
        {
            opened.timeline.go_to(frame.round());
            return None;
        }
        if response.drag_started_by(PointerButton::Primary)
            && let Some(origin) = origin
        {
            match view.under(animation, origin) {
                Some(keys) => {
                    choose_keys(opened, keys, modifiers.shift, true);
                    self.begin(opened, view.scale.frame(origin.x), None, true);
                }
                None => self.area = Some(origin),
            }
            return None;
        }
        if let Some(start) = self.area {
            let area = Rect::from_two_pos(start, mouse);
            let painter = ui.painter_at(frames);
            painter.rect_filled(area, 0.0, CHOSEN.gamma_multiply(AREA_OPACITY));
            painter.rect_stroke(area, 0.0, Stroke::new(1.0, CHOSEN), egui::StrokeKind::Inside);
            if !ui.input(|input| input.pointer.primary_down()) {
                self.area = None;
                let keys = view.inside(animation, area);
                choose_keys(opened, keys, modifiers.shift, false);
            }
            return None;
        }
        let under = view.under(animation, mouse);
        if response.clicked() {
            let keys = under.clone().unwrap_or_default();
            if modifiers.shift {
                let mut chosen = opened.session.state().keys.clone();
                chosen.toggle(&keys);
                opened.session.choose_keys(chosen);
            } else {
                opened.session.choose_keys(keys);
            }
        }
        if response.secondary_clicked() {
            if let Some(keys) = under {
                choose_keys(opened, keys, false, true);
            }
            return Some(WorkCommand::Open(WorkMenu::Keys));
        }
        if !response.contains_pointer() || ui.ctx().egui_wants_keyboard_input() {
            return None;
        }
        let pressed = |key| ui.input_mut(|input| input.consume_key(Modifiers::NONE, key));
        if pressed(Key::G) {
            self.begin(opened, frame, None, false);
        } else if pressed(Key::S) {
            let pivot = opened.timeline.frame;
            self.begin(opened, frame, Some(pivot), false);
        } else {
            return asked_key_command(ui);
        }
        None
    }

    /// Makes the chosen keys follow the mouse.
    fn begin(&mut self, opened: &mut OpenedModel, from: f32, pivot: Option<f32>, is_held: bool) {
        let moved = KeyMove { from, pivot, is_held };
        let started = opened.session.start(EditOperation::EditKeys(moved.edit(from)));
        if opened.follow_result(started) {
            self.moved = Some(moved);
        }
    }

    fn follow_move(&mut self, ui: &Ui, moved: KeyMove, frame: f32, opened: &mut OpenedModel) {
        let adjusted = opened.session.adjust(EditOperation::EditKeys(moved.edit(frame)));
        opened.follow_result(adjusted);
        let (is_done, is_left) = ui.input_mut(|input| {
            let is_let_go = if moved.is_held {
                !input.pointer.primary_down()
            } else {
                input.pointer.primary_pressed() || input.consume_key(Modifiers::NONE, Key::Enter)
            };
            (is_let_go, input.pointer.secondary_pressed())
        });
        if is_left {
            self.cancel(opened);
        } else if is_done {
            self.moved = None;
            opened.session.confirm();
        }
    }
}

/// Chooses keys, those that are chosen staying so when `keeps` tells it or when these ones are among them.
fn choose_keys(opened: &mut OpenedModel, keys: KeySelection, keeps: bool, keeps_own: bool) {
    let before = &opened.session.state().keys;
    if keeps_own && before.has_all(&keys) {
        return;
    }
    let mut chosen = if keeps {
        before.clone()
    } else {
        KeySelection::default()
    };
    chosen.keys.extend(&keys.keys);
    opened.session.choose_keys(chosen);
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use capsule_model::scene::PieceAnimation;

    use super::*;

    /// The joints that move, as the sheet of a movement without any selected joint lists them.
    #[test]
    fn a_movement_without_keys_has_a_single_line() {
        let rows = KeyRow::of(&PieceAnimation::default(), &BTreeSet::new());
        assert_eq!(rows, [KeyRow::All]);
    }
}
