use capsule_authoring::bench::{BenchChange, NewDefinition, Workbench};
use capsule_content::definition::DefinitionKind;
use capsule_content::definition::common::DefinitionId;
use capsule_content::layer::DefinitionKey;
use capsule_content::place::FieldPlace;
use egui::{Grid, Id, Key, Modal, RichText, TextEdit, Ui};
use toml::{Table, Value};

use crate::content_editor::choices::{Choice, ValueNames, is_localised};
use crate::content_editor::fields::ChoicePicker;
use crate::editor::identifier;
use crate::panel_look::PanelStyle;

const WIDTH: f32 = 360.0;
const PICKER_WIDTH: f32 = 230.0;
const TITLE_SIZE: f32 = 18.0;
/// Text of the editor that asks the name.
const NAME: &str = "name";

/// Asks what a new definition is.
#[derive(Debug, Clone)]
pub struct NewDialog {
    kind: DefinitionKind,
    name: String,
    /// The definition it is a copy of.
    base: Option<DefinitionId>,
    /// Whether the name takes the keys on the next picture.
    takes_keys: bool,
}

/// What the player has said.
#[derive(Debug, Clone, PartialEq)]
pub enum NewAnswer {
    /// Makes the definition.
    Make(DefinitionKey, Vec<BenchChange>),
    /// Makes nothing.
    Leave,
}

impl NewDialog {
    /// Asks for a definition of a kind, which is a copy of one if the player does not say anything else.
    pub fn new(kind: DefinitionKind, base: Option<DefinitionId>) -> Self {
        Self {
            kind,
            name: String::new(),
            base,
            takes_keys: true,
        }
    }

    /// Draws the questions, `known` being the definitions that can be copied.
    pub fn show(&mut self, ui: &Ui, names: ValueNames, known: &[Choice]) -> Option<NewAnswer> {
        let texts = names.texts;
        let form = names.forms.values().find(|form| form.kind == Some(self.kind));
        let start = form.and_then(|form| form.start.as_ref());
        let must_copy = start.is_none_or(|start| start.base.is_some());
        let modal = Modal::new(Id::unique("new definition")).frame(PanelStyle::frame().corner_radius(6.0));
        let response = modal.show(ui.ctx(), |ui| {
            ui.set_width(WIDTH);
            ui.label(RichText::new(names.kind(self.kind)).size(TITLE_SIZE).strong());
            Grid::new("new definition").num_columns(2).show(ui, |ui| {
                ui.label(names.field(NAME));
                let field = ui.add(TextEdit::singleline(&mut self.name).desired_width(PICKER_WIDTH));
                if std::mem::take(&mut self.takes_keys) {
                    field.request_focus();
                }
                ui.end_row();
                ui.label(texts.interface("copy_of"));
                let base = self.base.as_ref().map_or_else(String::new, ToString::to_string);
                let nothing = Choice {
                    value: String::new().into(),
                    label: texts.interface("none").to_owned(),
                    said: None,
                    colour: None,
                    names: None,
                };
                let choices = (!must_copy).then_some(nothing).into_iter();
                let choices = choices.chain(known.iter().cloned()).collect::<Vec<_>>();
                let picker = ChoicePicker {
                    colours: None,
                    choices: &choices,
                    texts,
                    width: PICKER_WIDTH,
                };
                if let Some(chosen) = picker.show(ui, "copied", &Value::String(base)) {
                    self.base = chosen.as_str().and_then(|id| id.parse().ok());
                }
                ui.end_row();
            });
            let key = self.key(names.bench);
            let mut answer = None;
            ui.horizontal(|ui| {
                let is_ready = key.is_some() && (self.base.is_some() || !must_copy);
                let make = egui::Button::new(RichText::new(texts.interface("create")).strong());
                let enters = ui.input(|input| input.key_pressed(Key::Enter));
                if (ui.add_enabled(is_ready, make).clicked() || (enters && is_ready))
                    && let Some(key) = &key
                {
                    let named = start.and_then(|start| start.named.as_ref());
                    let made = NewDefinition {
                        key: key.clone(),
                        base: self.base.clone(),
                        names: named.map_or_else(Table::new, |place| self.names(place, names)),
                    };
                    let changes = made.changes(names.bench, start);
                    answer = Some(NewAnswer::Make(made.key, changes));
                }
                if ui.button(texts.interface("close")).clicked() {
                    answer = Some(NewAnswer::Leave);
                }
                if let Some(key) = &key {
                    ui.weak(key.id.to_string());
                }
            });
            answer
        });
        let is_left = response.should_close().then_some(NewAnswer::Leave);
        response.inner.or(is_left)
    }

    /// The name of the definition among the others, which no other one has.
    fn key(&self, bench: &Workbench) -> Option<DefinitionKey> {
        let start = identifier(self.name.trim());
        if !start.contains(|letter: char| letter.is_ascii_alphanumeric()) {
            return None;
        }
        let ids = std::iter::once(start.clone()).chain((2..).map(|number| format!("{start}_{number}")));
        let keys = ids.map_while(|id| {
            Some(DefinitionKey {
                kind: self.kind,
                id: id.parse().ok()?,
            })
        });
        let is_free = |key: &DefinitionKey| {
            let is_below = bench.below().definitions().contains_key(key);
            !is_below && !bench.draft().definitions.contains_key(key)
        };
        keys.into_iter().find(is_free)
    }

    /// The name in the languages of the player and in those of what is copied.
    fn names(&self, place: &FieldPlace, names: ValueNames) -> Table {
        let base = self.base.as_ref().map(|id| DefinitionKey {
            kind: self.kind,
            id: id.clone(),
        });
        let copied = base.and_then(|key| place.read(names.bench.table(&key)?));
        let copied = copied.filter(|name| is_localised(name)).and_then(Value::as_table);
        let copied = copied.into_iter().flat_map(Table::keys);
        let languages = names.texts.languages().iter().chain(copied);
        languages
            .map(|language| (language.clone(), Value::from(self.name.trim())))
            .collect()
    }
}
