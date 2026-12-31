use capsule_authoring::bench::BenchChange;
use capsule_authoring::knowledge::ValueShape;
use egui::{Align, Frame, Layout, Margin, RichText, Ui};
use toml::Value;

use super::{
    COPY, FieldCard, FieldSpot, FormAnswer, FormView, NewValue, REMOVE, ValueView, small_button, small_icon,
};
use crate::panel_look::Icon;

const ADD: &str = "+";
const UP: &str = "\u{25b2}";
const DOWN: &str = "\u{25bc}";
const CARD_MARGIN: i8 = 4;
/// Steps to an item of a field of the definition itself: the field, then the position.
const ITEM_STEPS: usize = 2;
/// Least width that is left on a line for another item.
const NARROWEST_TEXT: f32 = 310.0;
const NARROWEST_NUMBER: f32 = 120.0;

/// What changes the items of a list.
#[derive(Debug, Clone, Copy)]
pub struct ListView<'a>(pub FormView<'a>);

/// What the items of a list are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ItemStyle {
    /// Values on the same line.
    Line,
    /// Tables, that open one by one.
    Cards,
    /// Lists.
    Groups,
}

impl ListView<'_> {
    /// Draws the items, and what adds another one.
    pub fn show(&self, ui: &mut Ui, spot: &FieldSpot, changes: &mut FormAnswer) {
        let items = spot.items();
        match self.style(spot) {
            ItemStyle::Line => {
                ui.horizontal_wrapped(|ui| {
                    for (position, item) in items.iter().enumerate() {
                        let least = if item.is_str() {
                            NARROWEST_TEXT
                        } else {
                            NARROWEST_NUMBER
                        };
                        if ui.available_size_before_wrap().x < least {
                            ui.end_row();
                        }
                        self.show_on_line(ui, &spot.item(position), position, item, changes);
                    }
                    if !self.is_fixed(spot) {
                        self.show_adder(ui, spot, changes);
                    }
                });
            }
            ItemStyle::Cards => {
                ui.vertical(|ui| {
                    for position in 0..items.len() {
                        self.show_card(ui, &spot.item(position), position, items.len(), changes);
                    }
                    self.show_adder(ui, spot, changes);
                });
            }
            ItemStyle::Groups => {
                ui.vertical(|ui| {
                    for position in 0..items.len() {
                        self.show_group(ui, &spot.item(position), position, items.len(), changes);
                    }
                    self.show_adder(ui, spot, changes);
                });
            }
        }
    }

    /// What the items are, those of the other definitions telling it when there is none.
    fn style(&self, spot: &FieldSpot) -> ItemStyle {
        let shape = spot.items().first().map(ValueShape::of);
        let known = || spot.known?.items.as_ref()?.shapes.iter().next_back().copied();
        match shape.or_else(known) {
            Some(ValueShape::List) => ItemStyle::Groups,
            Some(ValueShape::Table) => ItemStyle::Cards,
            _ => ItemStyle::Line,
        }
    }

    /// Whether the list always has the same number of items, which have names.
    fn is_fixed(&self, spot: &FieldSpot) -> bool {
        let is_named = spot.field.is_some_and(|field| !field.items.is_empty());
        let numbers = spot
            .items()
            .iter()
            .all(|item| item.is_integer() || item.is_float());
        is_named && numbers && !spot.items().is_empty()
    }

    /// The name of an item, if the form gives one.
    fn item_name(&self, spot: &FieldSpot, position: usize) -> Option<String> {
        // The names are those of the items of the field itself, and not of those of its items.
        let names = &spot.field.filter(|_| spot.depth == 1)?.items;
        let name = names.get(position).or_else(|| names.last())?;
        let name = self.0.names.field(name);
        let is_shared = position + 1 >= names.len() && names.len() <= 1;
        Some(if is_shared {
            format!("{name} {}", position + 1)
        } else {
            name
        })
    }

    fn show_on_line(
        &self,
        ui: &mut Ui,
        spot: &FieldSpot,
        position: usize,
        item: &Value,
        changes: &mut FormAnswer,
    ) {
        ui.horizontal(|ui| {
            if let Some(name) = self.item_name(spot, position).filter(|_| !item.is_str()) {
                ui.weak(name);
            }
            ValueView(self.0).show(ui, spot, item, changes);
            let is_named = spot.field.is_some_and(|field| !field.items.is_empty());
            if (item.is_str() || !is_named)
                && small_button(ui, REMOVE, self.0.names.texts.interface("remove"))
            {
                changes.push(BenchChange::Take {
                    key: spot.key.clone(),
                    place: spot.place.clone(),
                });
            }
        });
    }

    fn show_card(
        &self,
        ui: &mut Ui,
        spot: &FieldSpot,
        position: usize,
        count: usize,
        changes: &mut FormAnswer,
    ) {
        let name = self.item_name(spot, position);
        let title = name.unwrap_or_else(|| (position + 1).to_string());
        let card = FieldCard {
            view: self.0,
            spot,
            title,
        };
        card.show(ui, changes, |ui, changes| {
            self.show_tools(ui, spot, position, count, changes)
        });
    }

    fn show_group(
        &self,
        ui: &mut Ui,
        spot: &FieldSpot,
        position: usize,
        count: usize,
        changes: &mut FormAnswer,
    ) {
        let frame = Frame::group(ui.style()).inner_margin(Margin::same(CARD_MARGIN));
        frame.show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let name = self.item_name(spot, position);
                ui.label(RichText::new(name.unwrap_or_else(|| (position + 1).to_string())).strong());
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    self.show_tools(ui, spot, position, count, changes);
                });
            });
            self.show(ui, spot, changes);
        });
    }

    /// What moves, copies and removes an item.
    fn show_tools(
        &self,
        ui: &mut Ui,
        spot: &FieldSpot,
        position: usize,
        count: usize,
        changes: &mut FormAnswer,
    ) {
        let texts = self.0.names.texts;
        let (key, place) = (&spot.key, &spot.place);
        let to = |to| BenchChange::Move {
            key: key.clone(),
            place: place.clone(),
            to,
        };
        if small_button(ui, REMOVE, texts.interface("remove")) {
            changes.push(BenchChange::Take {
                key: key.clone(),
                place: place.clone(),
            });
        }
        if small_button(ui, COPY, texts.interface("duplicate"))
            && let Some(value) = spot.value()
        {
            changes.push(BenchChange::Insert {
                key: key.clone(),
                place: place.clone(),
                value: value.clone(),
            });
        }
        ui.add_enabled_ui(position + 1 < count, |ui| {
            if small_button(ui, DOWN, texts.interface("move_down")) {
                changes.push(to(position + 1));
            }
        });
        ui.add_enabled_ui(position > 0, |ui| {
            if small_button(ui, UP, texts.interface("move_up")) {
                changes.push(to(position - 1));
            }
        });
        let is_watched = |name: &str| self.0.watched.iter().any(|watched| watched == name);
        if place.0.len() == ITEM_STEPS
            && place.first_field().is_some_and(is_watched)
            && small_icon(ui, Icon::Play, texts.interface("watch"))
        {
            changes.watched = Some(place.clone());
        }
    }

    /// What adds an item at the end, which asks what it is when it can be several things.
    fn show_adder(&self, ui: &mut Ui, spot: &FieldSpot, changes: &mut FormAnswer) {
        let end = spot.items().len();
        let mut add = |value: Value| {
            changes.push(BenchChange::Insert {
                key: spot.key.clone(),
                place: spot.place.item(end),
                value,
            });
        };
        let holds_lists = self.style(spot) == ItemStyle::Groups;
        let form = self.0.form(spot).filter(|_| !holds_lists);
        let sorts = form.and_then(|form| Some((form, form.sorts.as_ref()?)));
        if let Some((form, sorts)) = sorts {
            ui.menu_button(ADD, |ui| {
                for sort in &sorts.each {
                    let name = self.0.names.choice(sort.name.as_deref().unwrap_or(&sort.value));
                    if ui.button(name).clicked() {
                        add(NewValue::sorted(form, sort));
                        ui.close();
                    }
                }
            });
        } else if ui.small_button(ADD).clicked() {
            let known = spot.known.and_then(|known| known.items.as_deref());
            add(if holds_lists {
                Value::Array(Vec::new())
            } else {
                NewValue::of(spot.field, known)
            });
        }
    }
}
