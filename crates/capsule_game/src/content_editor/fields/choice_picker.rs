use std::hash::Hash;

use capsule_model::text::MarkedText;
use egui::{Color32, ComboBox, Id, ScrollArea, TextEdit, TextStyle, Ui, WidgetText};
use toml::Value;

use super::{LetterColours, show_colour};
use crate::content_editor::choices::Choice;
use crate::interface::InterfaceTexts;

const LIST_HEIGHT: f32 = 320.0;
const LIST_WIDTH: f32 = 340.0;
/// Fewest choices from which the list can be searched.
const FEWEST_SEARCHED: usize = 12;
/// Most letters of a choice in the button that shows it.
const LONGEST_LABEL: usize = 60;
/// What ends a label that is cut.
const CUT: char = '\u{2026}';

/// Chooses one of the values that a field can have.
#[derive(Debug, Clone, Copy)]
pub struct ChoicePicker<'a> {
    /// The values.
    pub choices: &'a [Choice],
    /// The texts of the editor.
    pub texts: &'a InterfaceTexts,
    /// Width of the button.
    pub width: f32,
    /// The colours of the letters of what is said, if they have some.
    pub colours: Option<LetterColours<'a>>,
}

impl ChoicePicker<'_> {
    /// Draws the button that has the value, and gives another one when the player chooses it.
    pub fn show(&self, ui: &mut Ui, id: impl Hash + std::fmt::Debug, value: &Value) -> Option<Value> {
        let id = ui.make_persistent_id(id);
        let current = self.choices.iter().find(|choice| choice.value == *value);
        let label = current.map_or_else(|| raw(value).into(), |choice| self.label(ui, choice));
        let mut chosen = None;
        ui.horizontal(|ui| {
            if let Some(colour) = current.and_then(|choice| choice.colour) {
                show_colour(ui, colour);
            }
            let list = ComboBox::from_id_salt(id)
                .width(self.width)
                .height(LIST_HEIGHT)
                .selected_text(label)
                .truncate();
            list.show_ui(ui, |ui| chosen = self.show_list(ui, id, value));
        });
        chosen
    }

    fn show_list(&self, ui: &mut Ui, id: Id, value: &Value) -> Option<Value> {
        ui.set_min_width(LIST_WIDTH.min(ui.ctx().content_rect().width() / 2.0));
        let mut search = String::new();
        if self.choices.len() >= FEWEST_SEARCHED {
            let kept = id.with("search");
            search = ui
                .data_mut(|data| data.get_temp::<String>(kept))
                .unwrap_or_default();
            let field = TextEdit::singleline(&mut search).hint_text(self.texts.interface("search"));
            let field = ui.add(field.desired_width(f32::INFINITY));
            if !ui.memory(|memory| memory.focused().is_some()) {
                field.request_focus();
            }
            ui.data_mut(|data| data.insert_temp(kept, search.clone()));
        }
        let wanted = search.to_lowercase();
        let found = self.choices.iter().filter(|choice| {
            wanted.is_empty()
                || choice.label.to_lowercase().contains(&wanted)
                || raw(&choice.value).to_lowercase().contains(&wanted)
        });
        let found: Vec<_> = found.collect();
        let height = ui.text_style_height(&egui::TextStyle::Button) + ui.spacing().button_padding.y * 2.0;
        let mut chosen = None;
        let list = ScrollArea::vertical()
            .max_height(LIST_HEIGHT)
            .auto_shrink([false, true]);
        list.show_rows(ui, height, found.len(), |ui, rows| {
            for choice in found.get(rows).unwrap_or_default() {
                ui.horizontal(|ui| {
                    if let Some(colour) = choice.colour {
                        show_colour(ui, colour);
                    }
                    let is_current = choice.value == *value;
                    let row = ui.selectable_label(is_current, self.label(ui, choice));
                    if row.on_hover_text(raw(&choice.value)).clicked() {
                        chosen = Some(choice.value.clone());
                    }
                });
            }
        });
        if chosen.is_some() {
            ui.close();
        }
        chosen
    }

    /// What the player reads for a choice, on a single line and without its end when it is long.
    fn label(&self, ui: &Ui, choice: &Choice) -> WidgetText {
        let short = |text: &MarkedText| text.on_one_line().shortened(LONGEST_LABEL, CUT);
        if let Some((colours, said)) = self.colours.zip(choice.said.as_ref()) {
            let font = TextStyle::Button.resolve(ui.style());
            return colours.job(&short(said), &font, Color32::PLACEHOLDER).into();
        }
        short(&MarkedText::read(&choice.label)).plain().into()
    }
}

/// A value as it is written.
fn raw(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        value => value.to_string(),
    }
}
