use std::collections::BTreeSet;

use capsule_authoring::bench::BenchChange;
use egui::{Align, Layout, TextEdit, Ui, vec2};
use toml::{Table, Value};

use super::{FieldSpot, FormAnswer, LetterColours, MarkedField};
use crate::interface::InterfaceTexts;

/// The languages of the editions of the game.
const LANGUAGES: [&str; 4] = ["en", "fr", "de", "ja"];
const CODE_WIDTH: f32 = 22.0;

/// A text in several languages, with a line for each one.
#[derive(Debug, Clone, Copy)]
pub struct LanguageRows<'a> {
    /// The texts of the editor.
    pub texts: &'a InterfaceTexts,
    /// Width of the lines.
    pub width: f32,
    /// The colours that the letters can have, if they can have some.
    pub colours: Option<LetterColours<'a>>,
}

impl LanguageRows<'_> {
    /// Draws the lines.
    pub fn show(&self, ui: &mut Ui, spot: &FieldSpot, text: &Table, changes: &mut FormAnswer) {
        let mut shown = BTreeSet::new();
        // The languages of the player come first.
        let own = self.texts.languages().iter().map(String::as_str);
        let own = own.filter(|code| LANGUAGES.contains(code));
        let all = own.chain(LANGUAGES).chain(text.keys().map(String::as_str));
        ui.vertical(|ui| {
            for code in all.filter(|code| shown.insert(*code)) {
                ui.horizontal(|ui| {
                    let size = vec2(CODE_WIDTH, ui.spacing().interact_size.y);
                    ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
                        ui.set_min_width(CODE_WIDTH);
                        ui.weak(code);
                    });
                    let mut written = text
                        .get(code)
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned();
                    let id = ui.make_persistent_id((spot.place.to_string(), code));
                    let width = self.width - CODE_WIDTH;
                    let is_changed = if let Some(colours) = self.colours {
                        let texts = self.texts;
                        MarkedField {
                            colours,
                            texts,
                            width,
                        }
                        .show(ui, id, &mut written)
                    } else {
                        let rows = written.lines().count().max(1);
                        let field = TextEdit::multiline(&mut written).id(id);
                        let field = field.desired_rows(rows).desired_width(width);
                        ui.add(field).changed()
                    };
                    if is_changed {
                        let place = spot.place.field(code);
                        let key = spot.key.clone();
                        // The text stays one while its last language is written again.
                        changes.push(if written.is_empty() && text.len() > 1 {
                            BenchChange::Take { key, place }
                        } else {
                            let value = Value::String(written);
                            BenchChange::Set { key, place, value }
                        });
                        // A language that says nothing would hide what the others say.
                        let empty = text.iter().filter(|(other, value)| {
                            other.as_str() != code && value.as_str().is_some_and(str::is_empty)
                        });
                        changes.changes.extend(empty.map(|(other, _)| BenchChange::Take {
                            key: spot.key.clone(),
                            place: spot.place.field(other),
                        }));
                    }
                });
            }
        });
    }
}
