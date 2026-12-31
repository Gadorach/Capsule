use std::ops::RangeInclusive;

use capsule_authoring::bench::BenchChange;
use capsule_content::definition::form::{ChoiceSource, FormNames, FormPiece};
use capsule_model::text::MarkedText;
use egui::containers::menu::MenuButton;
use egui::{Button, DragValue, TextEdit, Ui};
use toml::{Table, Value};

use super::{
    ChoicePicker, FieldSpot, FormAnswer, FormView, LanguageRows, LetterColours, show_colour, small_button,
};
use crate::content_editor::choices::SeenColours;
use crate::content_editor::preview::HeardItem;
use crate::model_editor::ModelPlace;

const WIDTH: f32 = 260.0;
const NARROWEST: f32 = 120.0;
/// Widest line of a text in several languages.
const TEXT_WIDTH: f32 = 390.0;
/// Number of steps of the mouse from the least number of a field to the greatest one.
const DRAG_STEPS: f64 = 400.0;
/// Greatest change of a whole number for a step of the mouse.
const FASTEST_WHOLE: f64 = 20.0;
const SLOWEST_WHOLE: f64 = 0.05;
const DECIMALS: RangeInclusive<usize> = 0..=4;
const WRITE: &str = "\u{270e}";
const LIST: &str = "\u{2261}";

/// What changes a value that has no field and no item.
#[derive(Debug, Clone, Copy)]
pub struct ValueView<'a>(pub FormView<'a>);

impl ValueView<'_> {
    /// Draws what changes the value.
    pub fn show(&self, ui: &mut Ui, spot: &FieldSpot, value: &Value, changes: &mut FormAnswer) {
        let set = |value: Value| BenchChange::Set {
            key: spot.key.clone(),
            place: spot.place.clone(),
            value,
        };
        let texts = self.0.names.texts;
        let width = (ui.available_width() - ui.spacing().interact_size.x).clamp(NARROWEST, WIDTH);
        if let Value::Boolean(is_on) = value {
            let mut is_on = *is_on;
            if ui.checkbox(&mut is_on, "").changed() {
                changes.push(set(Value::Boolean(is_on)));
            }
            return;
        }
        let choices = self.0.names.choices(spot.field, spot.known, spot.table);
        let palette = spot.field.and_then(|field| field.palette.as_ref());
        let palette = palette.and_then(|palette| self.0.names.library.palettes.get(palette));
        let colours = palette.map(LetterColours);
        let is_message = spot
            .field
            .is_some_and(|field| matches!(field.from[..], [ChoiceSource::Messages(_)]));
        if let Value::Table(text) = value {
            LanguageRows {
                texts,
                width: ui.available_width().min(TEXT_WIDTH),
                colours,
            }
            .show(ui, spot, text, changes);
            let first = choices.iter().flat_map(|choices| choices.iter()).next();
            if let Some(first) = first.filter(|_| is_message)
                && small_button(ui, LIST, texts.interface("game_text"))
            {
                changes.push(set(first.value.clone()));
            }
            return;
        }
        if let Some(choices) = choices {
            let seen = self.seen(spot);
            let choices = match seen.first() {
                Some(colours) => colours.paint(&choices),
                None => choices,
            };
            let picker = ChoicePicker {
                choices: &choices,
                texts,
                width,
                colours,
            };
            if let Some(chosen) = picker.show(ui, spot.place.to_string(), value) {
                changes.push(set(chosen));
            }
            if let Some(place) = self.show_pieces(ui, &seen, value) {
                changes.model = Some(place);
            }
            let named = choices.iter().find(|choice| choice.value == *value);
            if let Some(key) = named.and_then(|choice| choice.names.clone()) {
                self.0.show_player(ui, HeardItem::whole(key), changes);
            }
            if is_message && small_button(ui, WRITE, texts.interface("own_text")) {
                let chosen = choices.iter().find(|choice| choice.value == *value);
                let said = chosen.and_then(|choice| choice.said.as_ref());
                let text = said.map(MarkedText::write).unwrap_or_default();
                // The end of the last line is not a part of what the player writes.
                changes.push(set(self.written(text.trim_end().to_owned())));
            }
            return;
        }
        match value {
            Value::Integer(_) | Value::Float(_) => {
                if let Some(value) = self.show_number(ui, spot, value) {
                    changes.push(set(value));
                }
                if spot.field.is_some_and(|field| field.is_written)
                    && small_button(ui, WRITE, texts.interface("own_text"))
                {
                    changes.push(set(self.written(String::new())));
                }
            }
            Value::String(text) => {
                let mut text = text.clone();
                let rows = text.lines().count();
                let field = if rows > 1 {
                    TextEdit::multiline(&mut text).desired_rows(rows)
                } else {
                    TextEdit::singleline(&mut text)
                };
                let field = field.id_salt(spot.place.to_string()).desired_width(width);
                if ui.add(field).changed() {
                    changes.push(set(Value::String(text)));
                }
            }
            value => {
                ui.label(value.to_string());
            }
        }
    }

    /// Draws what opens the pieces that have the colour of a value, and gives the keys of the one the player chooses.
    fn show_pieces(&self, ui: &mut Ui, seen: &[SeenColours], value: &Value) -> Option<ModelPlace> {
        let hint = self.0.names.texts.interface("edit_colour");
        match seen {
            [] => None,
            [only] => small_button(ui, WRITE, hint).then(|| only.place(value)).flatten(),
            pieces => {
                let button = Button::new(WRITE).small().frame(false);
                let (button, shown) = MenuButton::from_button(button).ui(ui, |ui| {
                    let mut chosen = None;
                    for colours in pieces {
                        if self.show_piece(ui, colours, value) {
                            chosen = colours.place(value);
                        }
                    }
                    chosen
                });
                button.on_hover_text(hint);
                shown?.inner
            }
        }
    }

    /// Draws the name of a piece with the colour that a value has on it, and tells whether the player chooses it.
    fn show_piece(&self, ui: &mut Ui, colours: &SeenColours, value: &Value) -> bool {
        let row = ui.horizontal(|ui| {
            if let Some(colour) = colours.colour(value) {
                show_colour(ui, colour);
            }
            ui.button(self.0.names.choice(&colours.piece.name)).clicked()
        });
        row.inner
    }

    /// The colours that the values have on each of the pieces that show them.
    fn seen(&self, spot: &FieldSpot) -> Vec<SeenColours> {
        let forms = spot.field.map_or(&[][..], |field| &field.seen_on);
        let seen = forms.iter().filter_map(|form| self.seen_on(spot, form));
        seen.collect()
    }

    fn seen_on(&self, spot: &FieldSpot, form: &FormPiece) -> Option<SeenColours> {
        let names = self.0.names;
        let owner = form.of.key(FormNames::of(&spot.key.id)).ok()?;
        let item = spot.beside(&form.item).value()?.as_integer()?;
        let piece = form.seen(names.bench.table(&owner)?, item.try_into().ok()?)?;
        names.shelf.colours(&piece, names.library)
    }

    /// A text of the player, in the first of the languages of the game.
    fn written(&self, text: String) -> Value {
        let language = self.0.names.texts.languages().first().cloned();
        Value::Table(Table::from_iter([(
            language.unwrap_or_default(),
            Value::String(text),
        )]))
    }

    fn show_number(&self, ui: &mut Ui, spot: &FieldSpot, value: &Value) -> Option<Value> {
        let field = spot.field;
        let told = field.and_then(|field| field.range);
        let seen = spot.known.and_then(|known| known.range);
        let is_whole = spot.known.is_none_or(|known| known.is_whole()) && value.is_integer();
        let [least, most] = told.or(seen).unwrap_or([0.0, DRAG_STEPS]);
        let mut speed = (most - least) / DRAG_STEPS;
        if is_whole {
            speed = speed.clamp(SLOWEST_WHOLE, FASTEST_WHOLE);
        }
        let unit = field.and_then(|field| field.unit.as_deref());
        let unit = unit.map(|unit| format!(" {}", self.0.names.choice(unit)));
        let limits = |drag| match told {
            Some([least, most]) => DragValue::range(drag, least..=most),
            None => drag,
        };
        if is_whole {
            let mut number = value.as_integer()?;
            let drag = DragValue::new(&mut number)
                .speed(speed)
                .suffix(unit.unwrap_or_default());
            return ui.add(limits(drag)).changed().then_some(Value::Integer(number));
        }
        let mut number = match value {
            Value::Integer(number) => *number as f64,
            value => value.as_float()?,
        };
        let drag = DragValue::new(&mut number)
            .speed(if speed > 0.0 { speed } else { 1.0 / DRAG_STEPS })
            .max_decimals(*DECIMALS.end())
            .suffix(unit.unwrap_or_default());
        ui.add(limits(drag)).changed().then_some(Value::Float(number))
    }
}
