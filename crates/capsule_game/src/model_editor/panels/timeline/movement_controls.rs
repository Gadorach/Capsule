use std::sync::Arc;

use capsule_modelling::document::DocumentMovement;
use egui::emath::format_with_decimals_in_range;
use egui::{Button, ComboBox, DragValue, PopupCloseBehavior, ScrollArea, TextEdit, Ui, WidgetText};

use super::key_value::show_key_value;
use crate::interface::InterfaceTexts;
use crate::model_editor::opened::OpenedModel;
use crate::model_editor::panels::NodeLabels;
use crate::panel_look::Icon;

const MOVEMENT_WIDTH: f32 = 220.0;
const NAME_WIDTH: f32 = 160.0;
const LIST_HEIGHT: f32 = 300.0;
/// How many digits a moment between two frames has after its point.
const FRAME_DECIMALS: usize = 1;

/// Chooses the movement, and plays it.
#[derive(Debug, Clone, Default)]
pub(super) struct MovementControls {
    search: String,
}

impl MovementControls {
    /// Draws the line of the buttons.
    pub(super) fn show(&mut self, ui: &mut Ui, texts: &InterfaceTexts, opened: &mut OpenedModel) {
        self.choose_movement(ui, texts, opened);
        change_movement(ui, texts, opened);
        let is_played = opened.session.state().played().is_some();
        ui.add_enabled_ui(is_played, |ui| show_controls(ui, opened));
        show_key_value(ui, texts, opened);
    }

    fn choose_movement(&mut self, ui: &mut Ui, texts: &InterfaceTexts, opened: &mut OpenedModel) {
        let labels = NodeLabels {
            texts,
            document: opened.document(),
        };
        let movements = &opened.document().movements;
        let played = opened.session.state().played();
        let current = played.map_or_else(
            || WidgetText::from(texts.interface("at_rest")),
            |(_, movement)| labels.movement(movement).text(ui.style()).into(),
        );
        let before = played.map(|(position, _)| position);
        let mut chosen = before;
        ComboBox::from_id_salt("movement")
            .width(MOVEMENT_WIDTH)
            .height(LIST_HEIGHT)
            .selected_text(current)
            .close_behavior(PopupCloseBehavior::CloseOnClick)
            .show_ui(ui, |ui| {
                ui.add(TextEdit::singleline(&mut self.search).hint_text(texts.interface("search")));
                let wanted = self.search.to_lowercase();
                let names = movements.iter().enumerate();
                let names = names.filter(|(_, movement)| !movement.is_removed);
                let names = names.map(|(position, movement)| (position, labels.movement(movement)));
                let names: Vec<_> = names.filter(|(_, name)| name.has(&wanted)).collect();
                ui.selectable_value(&mut chosen, None, texts.interface("at_rest"));
                let height =
                    ui.text_style_height(&egui::TextStyle::Button) + ui.spacing().button_padding.y * 2.0;
                let list = ScrollArea::vertical().max_height(LIST_HEIGHT);
                list.show_rows(ui, height, names.len(), |ui, range| {
                    for (position, name) in names.get(range).unwrap_or_default() {
                        let name = name.text(ui.style());
                        ui.selectable_value(&mut chosen, Some(*position), name);
                    }
                });
            });
        if chosen != before {
            opened.play(chosen);
        }
    }
}

/// Adds, names and removes movements.
fn change_movement(ui: &mut Ui, texts: &InterfaceTexts, opened: &mut OpenedModel) {
    ui.menu_button(texts.interface("animation"), |ui| {
        let title = |title| Button::new(texts.interface(title));
        let part = opened.chosen_part();
        if ui.add(title("new")).clicked() {
            opened.session.end_change();
            opened
                .session
                .change("movement", |state| state.add_movement(part, false));
            opened.start_movement();
        }
        let played = opened.session.state().played();
        let Some((position, name)) = played.map(|(position, movement)| (position, movement.name.clone()))
        else {
            return;
        };
        if ui.add(title("duplicate")).clicked() {
            opened.session.end_change();
            opened
                .session
                .change("movement", |state| state.add_movement(part, true));
        }
        if ui.add(title("close_loop")).clicked() {
            opened.session.end_change();
            opened.session.change("movement", |state| state.close_movement());
        }
        if ui.add(title("delete")).clicked() {
            opened.session.end_change();
            opened.session.change("movement", |state| state.remove_movement());
        }
        ui.separator();
        let mut text = name.unwrap_or_default();
        let field = TextEdit::singleline(&mut text)
            .hint_text(texts.interface("name"))
            .desired_width(NAME_WIDTH);
        if ui.add(field).changed() {
            opened.session.change("movement name", |state| {
                if let Some(movement) = state.document.movements.get_mut(position) {
                    let movement: &mut DocumentMovement = Arc::make_mut(movement);
                    movement.name = Some(text).filter(|text| !text.is_empty());
                }
            });
        }
    });
}

fn show_controls(ui: &mut Ui, opened: &mut OpenedModel) {
    let timeline = &mut opened.timeline;
    if Icon::First.button(ui).clicked() {
        timeline.go_to(0.0);
    }
    let play = if timeline.is_playing {
        Icon::Pause
    } else {
        Icon::Play
    };
    if play.button(ui).clicked() {
        timeline.toggle();
    }
    if Icon::Last.button(ui).clicked() {
        timeline.go_to(timeline.length);
    }
    timeline.repeats ^= Icon::Repeat.choice(ui, timeline.repeats).clicked();
    let mut frame = timeline.frame;
    let field = frame_field(&mut frame).range(0.0..=timeline.length);
    if ui.add(field).changed() {
        timeline.go_to(frame);
    }
    ui.weak("/");
    let mut length = timeline.length;
    if ui.add(frame_field(&mut length)).changed() {
        opened.session.change("length", |state| state.set_length(length));
    }
}

/// Shows a moment in whole frames whenever it is one.
fn frame_field(frame: &mut f32) -> DragValue<'_> {
    let format = |frame: f64, _| format_with_decimals_in_range(frame, 0..=FRAME_DECIMALS);
    DragValue::new(frame)
        .max_decimals(FRAME_DECIMALS)
        .custom_formatter(format)
}
