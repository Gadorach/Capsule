use std::collections::BTreeSet;
use std::sync::LazyLock;

use capsule_authoring::bench::{BenchChange, Workbench};
use capsule_authoring::knowledge::{ContentKnowledge, ValueShape};
use capsule_content::definition::form::{FormDefinition, FormField, FormNames, FormPage, FormPreview};
use capsule_content::layer::DefinitionKey;
use capsule_content::place::{FieldPlace, FieldStep};
use egui::{Align, CollapsingHeader, Label, Layout, RichText, Ui, vec2};
use toml::{Table, Value};

use super::{
    FieldSpot, FileView, FormAnswer, HeldView, KeyedView, LABEL_WIDTH, ListView, NewValue, ValueView,
    small_button, small_icon,
};
use crate::content_editor::choices::{ValueNames, in_order, is_localised, is_text_of, on_one_line};
use crate::content_editor::neighbours::Neighbours;
use crate::content_editor::preview::HeardItem;
use crate::panel_look::Icon;

const RESET: &str = "\u{21ba}";
const ADD: &str = "+";
/// What separates the parts of what is told of a table.
const SEPARATOR: &str = " \u{b7} ";
/// Most values that tell what a table has, when no form chooses them.
const MOST_TOLD: usize = 4;

static NOTHING: LazyLock<Table> = LazyLock::new(Table::new);

/// Draws the fields of a definition, and gathers what the player changes.
#[derive(Debug, Clone, Copy)]
pub struct FormView<'a> {
    /// What the player reads.
    pub names: ValueNames<'a>,
    /// What the fields can have.
    pub knowledge: &'a ContentKnowledge,
    /// Names of the fields whose items can be shown beside the fields.
    pub watched: &'a [String],
    /// What is heard.
    pub heard: Option<&'a HeardItem>,
}

impl<'a> FormView<'a> {
    const fn bench(&self) -> &'a Workbench {
        self.names.bench
    }

    /// Draws a page of a definition.
    pub fn show_page(&self, ui: &mut Ui, key: &DefinitionKey, page: &'a FormPage, changes: &mut FormAnswer) {
        for field in &page.fields {
            self.show_field(ui, &self.spot(key, field), changes);
        }
    }

    /// Draws everything that a definition has.
    pub fn show_everything(&self, ui: &mut Ui, key: &DefinitionKey, changes: &mut FormAnswer) {
        let whole = self.whole(key.clone());
        self.show_unknown_table(ui, &whole, changes);
    }

    /// Draws what plays a definition or something of it, or what stops it, if it can be heard.
    pub fn show_player(&self, ui: &mut Ui, item: HeardItem, answer: &mut FormAnswer) {
        let form = self.names.form_of(item.key.kind);
        let preview = form.and_then(|form| form.preview.as_ref());
        // What has parts is only heard part by part.
        let can_play = |preview: &FormPreview| {
            preview.is_only_heard && preview.parts.is_empty() == item.entry.is_empty()
        };
        if !preview.is_some_and(can_play) {
            return;
        }
        let is_heard = self.heard == Some(&item);
        let (icon, hint) = if is_heard {
            (Icon::Stop, "stop")
        } else {
            (Icon::Play, "listen")
        };
        if small_icon(ui, icon, self.names.texts.interface(hint)) {
            answer.heard = Some(item);
        }
    }

    fn whole(&self, key: DefinitionKey) -> FieldSpot<'a> {
        FieldSpot {
            place: FieldPlace::default(),
            table: self.bench().table(&key).unwrap_or(&NOTHING),
            field: None,
            known: self.knowledge.of(key.kind),
            depth: 0,
            key,
        }
    }

    /// Where a field of a page is.
    fn spot(&self, key: &DefinitionKey, field: &'a FormField) -> FieldSpot<'a> {
        let names = FormNames::of(&key.id);
        let owner = field.of.as_ref().and_then(|owner| owner.key(names).ok());
        let whole = self.whole(owner.unwrap_or_else(|| key.clone()));
        whole.at(&names.place(&field.at), Some(field))
    }

    /// The form of the tables that are there.
    pub fn form(&self, spot: &FieldSpot<'a>) -> Option<&'a FormDefinition> {
        self.names.forms.get(spot.field?.form.as_ref()?)
    }

    /// What the player reads for a field.
    fn name_of(&self, spot: &FieldSpot) -> String {
        let name = spot.field.and_then(|field| field.name.as_deref());
        let last = spot.place.0.iter().rev().find_map(|step| match step {
            FieldStep::Field(name) => Some(name.as_str()),
            FieldStep::Item(_) => None,
        });
        self.names.field(name.or(last).unwrap_or_default())
    }

    /// Draws a field with its name, those that do not go with another value going away with a change.
    pub fn show_field(&self, ui: &mut Ui, spot: &FieldSpot<'a>, changes: &mut FormAnswer) {
        let first = changes.changes.len();
        self.show_named(ui, spot, changes);
        let Some(field) = spot.field.filter(|field| !field.without.is_empty()) else {
            return;
        };
        let neighbours = Neighbours {
            key: &spot.key,
            place: &spot.place,
            names: &field.without,
        };
        let is_back = |change: &BenchChange| {
            matches!(change, BenchChange::Reset { .. }) && change.place() == Some(&spot.place)
        };
        match changes.changes.get(first) {
            Some(change) if is_back(change) => changes.changes.extend(neighbours.reset()),
            Some(_) => changes.changes.extend(neighbours.take(self.bench())),
            None => {}
        }
    }

    fn show_named(&self, ui: &mut Ui, spot: &FieldSpot<'a>, changes: &mut FormAnswer) {
        let name = self.name_of(spot);
        if let Some(held) = spot.field.and_then(|field| field.holds.as_ref()) {
            self.show_line(ui, RichText::new(name), spot, false, changes, |ui, changes| {
                HeldView { spot, held }.show(ui, changes);
            });
            return;
        }
        let is_changed = self.bench().is_changed(&spot.key, &spot.place).unwrap_or(false);
        let mut title = RichText::new(name);
        if is_changed {
            title = title.color(ui.visuals().warn_fg_color);
        }
        if let Some(file) = spot.field.and_then(|field| field.file.as_ref()) {
            self.show_line(ui, title, spot, is_changed, changes, |ui, changes| {
                FileView { view: *self, file }.show(ui, spot, changes);
            });
            return;
        }
        let Some(value) = spot.value() else {
            self.show_line(ui, title, spot, is_changed, changes, |ui, changes| {
                self.show_absent(ui, spot, changes);
            });
            return;
        };
        let is_wide = match value {
            Value::Table(_) => !self.is_text(spot, value),
            Value::Array(items) => {
                items.iter().any(|item| item.is_table() || item.is_array()) || {
                    let known = spot.known.and_then(|known| known.items.as_deref());
                    let shapes = known.map(|known| &known.shapes);
                    items.is_empty()
                        && shapes.is_some_and(|shapes| {
                            shapes.contains(&ValueShape::Table) || shapes.contains(&ValueShape::List)
                        })
                }
            }
            _ => false,
        };
        if !is_wide {
            self.show_line(ui, title, spot, is_changed, changes, |ui, changes| {
                self.show_value(ui, spot, value, changes);
            });
            return;
        }
        let count = value.as_array().map(Vec::len);
        let title = count.map_or(title.clone(), |count| {
            let text = format!("{} ({count})", title.text());
            let counted = RichText::new(text);
            if is_changed {
                counted.color(ui.visuals().warn_fg_color)
            } else {
                counted
            }
        });
        let section = CollapsingHeader::new(title.strong())
            .id_salt((spot.key.to_string(), spot.place.to_string()))
            .default_open(spot.field.is_some());
        section.show(ui, |ui| {
            if is_changed && small_button(ui, RESET, self.names.texts.interface("restore")) {
                changes.push(BenchChange::Reset {
                    key: spot.key.clone(),
                    place: spot.place.clone(),
                });
            }
            self.show_value(ui, spot, value, changes);
        });
    }

    fn show_line(
        &self,
        ui: &mut Ui,
        title: RichText,
        spot: &FieldSpot,
        is_changed: bool,
        changes: &mut FormAnswer,
        show: impl FnOnce(&mut Ui, &mut FormAnswer),
    ) {
        ui.horizontal_top(|ui| {
            let height = ui.spacing().interact_size.y;
            let width = LABEL_WIDTH.min(ui.available_width() / 3.0);
            let layout = Layout::left_to_right(Align::Center);
            ui.allocate_ui_with_layout(vec2(width, height), layout, |ui| {
                ui.set_min_width(width);
                let title = ui.add(Label::new(title).truncate());
                title.on_hover_text(spot.place.to_string());
            });
            show(ui, changes);
            if is_changed && small_button(ui, RESET, self.names.texts.interface("restore")) {
                changes.push(BenchChange::Reset {
                    key: spot.key.clone(),
                    place: spot.place.clone(),
                });
            }
        });
    }

    /// Draws what changes a value.
    pub fn show_value(&self, ui: &mut Ui, spot: &FieldSpot<'a>, value: &Value, changes: &mut FormAnswer) {
        match value {
            Value::Array(_) => ListView(*self).show(ui, spot, changes),
            Value::Table(table) if spot.is_keyed(table) => KeyedView(*self).show(ui, spot, table, changes),
            Value::Table(_) if !self.is_text(spot, value) => self.show_table(ui, spot, changes),
            value => ValueView(*self).show(ui, spot, value, changes),
        }
    }

    /// Whether a value is a text in several languages, even when nothing is written yet.
    fn is_text(&self, spot: &FieldSpot, value: &Value) -> bool {
        let is_empty = value.as_table().is_some_and(Table::is_empty);
        let is_known = || spot.known.is_some_and(|known| is_text_of(known.fields.keys()));
        is_localised(value) || (is_empty && is_known())
    }

    /// Draws what puts a value where there is none.
    fn show_absent(&self, ui: &mut Ui, spot: &FieldSpot, changes: &mut FormAnswer) {
        ui.weak(self.names.texts.interface("none"));
        if small_button(ui, ADD, self.names.texts.interface("add")) {
            // Only a list has names for its items.
            let is_list = spot.field.is_some_and(|field| !field.items.is_empty())
                || spot
                    .known
                    .is_some_and(|known| known.shapes.contains(&ValueShape::List));
            changes.push(BenchChange::Set {
                key: spot.key.clone(),
                place: spot.place.clone(),
                value: if is_list {
                    Value::Array(Vec::new())
                } else {
                    NewValue::of(spot.field, spot.known)
                },
            });
        }
    }

    /// Draws the fields of a table, as its form tells or as they come.
    pub fn show_table(&self, ui: &mut Ui, spot: &FieldSpot<'a>, changes: &mut FormAnswer) {
        let Some(form) = self.form(spot) else {
            return self.show_unknown_table(ui, spot, changes);
        };
        let sort = form.sorts.as_ref().and_then(|sorts| {
            let value = spot.as_table()?.get(&sorts.field)?.as_str()?;
            sorts.each.iter().find(|sort| sort.value == value)
        });
        for field in sort.iter().flat_map(|sort| &sort.fields).chain(&form.fields) {
            self.show_field(ui, &spot.at(&field.at, Some(field)), changes);
        }
        self.show_others(ui, spot, form, changes);
    }

    /// Draws what a table has that its form does not tell.
    fn show_others(
        &self,
        ui: &mut Ui,
        spot: &FieldSpot<'a>,
        form: &FormDefinition,
        changes: &mut FormAnswer,
    ) {
        let told: BTreeSet<_> = form
            .every_field()
            .filter_map(|field| field.at.first_field())
            .collect();
        let kind = form.sorts.as_ref().map(|sorts| sorts.field.as_str());
        let names = spot.as_table().map(in_order).unwrap_or_default();
        let others = names
            .into_iter()
            .filter(|name| !told.contains(name) && kind != Some(name));
        let others = others.collect::<Vec<_>>();
        if others.is_empty() {
            return;
        }
        let title = RichText::new(self.names.texts.interface("others")).weak();
        let section =
            CollapsingHeader::new(title).id_salt((spot.key.to_string(), spot.place.to_string(), "others"));
        section.show(ui, |ui| {
            for name in others {
                self.show_field(ui, &spot.inside(name, None), changes);
            }
        });
    }

    fn show_unknown_table(&self, ui: &mut Ui, spot: &FieldSpot<'a>, changes: &mut FormAnswer) {
        let Some(table) = spot.as_table() else {
            return;
        };
        for name in in_order(table) {
            self.show_field(ui, &spot.inside(name, None), changes);
        }
        let missing = spot
            .known
            .map(|known| known.missing_fields(table))
            .unwrap_or_default();
        if missing.is_empty() {
            return;
        }
        ui.menu_button(ADD, |ui| {
            for name in missing {
                if ui.button(self.names.field(name)).clicked() {
                    let new = spot.inside(name, None);
                    changes.push(BenchChange::Set {
                        value: NewValue::of(None, new.known),
                        key: new.key,
                        place: new.place,
                    });
                    ui.close();
                }
            }
        });
    }

    /// What is told of something while it is closed.
    pub fn describe(&self, spot: &FieldSpot<'a>) -> String {
        let Some(value) = spot.value() else {
            return String::new();
        };
        if let Some(text) = self.names.text(value) {
            return text;
        }
        match value {
            Value::Table(table) => self.describe_table(spot, table),
            Value::Array(_) => {
                let items = (0..spot.items().len()).map(|position| self.describe(&spot.item(position)));
                let told = items.filter(|item| !item.is_empty());
                told.collect::<Vec<_>>().join(", ")
            }
            // What is so is told by its name.
            Value::Boolean(is_so) => is_so.then(|| self.name_of(spot)).unwrap_or_default(),
            Value::Float(number) => number.to_string(),
            value => {
                let choices = self.names.choices(spot.field, spot.known, spot.table);
                let choices = choices.iter().flat_map(|choices| choices.iter());
                let mut chosen = choices.filter(|choice| choice.value == *value);
                chosen.next().map_or_else(
                    || value.as_str().map_or_else(|| value.to_string(), str::to_owned),
                    |choice| on_one_line(&choice.label),
                )
            }
        }
    }

    fn describe_table(&self, spot: &FieldSpot<'a>, table: &Table) -> String {
        let mut told = Vec::new();
        if let Some(form) = self.form(spot) {
            if let Some(sorts) = &form.sorts {
                let value = table
                    .get(&sorts.field)
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                let sort = sorts.each.iter().find(|sort| sort.value == value);
                let name = sort.and_then(|sort| sort.name.as_deref()).unwrap_or(value);
                told.push(self.names.choice(name));
                let fields = sort.iter().flat_map(|sort| &sort.fields);
                let shown = fields.filter(|field| form.shows.is_empty() || form.shows.contains(&field.at));
                told.extend(shown.map(|field| self.describe(&spot.at(&field.at, Some(field)))));
            } else {
                let fields = form.shows.iter().map(|place| {
                    let field = form.fields.iter().find(|field| field.at == *place);
                    self.describe(&spot.at(place, field))
                });
                told.extend(fields);
            }
        } else {
            let simple = table
                .iter()
                .filter(|(_, value)| !value.is_table() && !value.is_array());
            let simple = simple.take(MOST_TOLD);
            told.extend(simple.map(|(name, _)| self.describe(&spot.inside(name, None))));
        }
        told.retain(|text| !text.is_empty());
        told.join(SEPARATOR)
    }
}
