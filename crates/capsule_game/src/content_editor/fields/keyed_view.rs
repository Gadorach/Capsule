use capsule_authoring::bench::BenchChange;
use egui::Ui;
use toml::Table;

use super::{COPY, FieldCard, FieldSpot, FormAnswer, FormView, REMOVE, small_button};
use crate::content_editor::choices::{free_name, in_order};
use crate::content_editor::preview::HeardItem;

/// What changes what a table has under free names.
#[derive(Debug, Clone, Copy)]
pub struct KeyedView<'a>(pub FormView<'a>);

impl KeyedView<'_> {
    /// Draws what there is under each name.
    pub fn show(&self, ui: &mut Ui, spot: &FieldSpot, table: &Table, changes: &mut FormAnswer) {
        let texts = self.0.names.texts;
        for name in in_order(table) {
            let entry = spot.entry(name);
            let card = FieldCard {
                view: self.0,
                spot: &entry,
                title: self.0.names.field(name),
            };
            card.show(ui, changes, |ui, changes| {
                let is_part = |name: &str| self.0.names.is_part(entry.key.kind, name);
                if spot.place.first_field().is_some_and(is_part) {
                    let item = HeardItem {
                        key: entry.key.clone(),
                        entry: name.to_owned(),
                    };
                    self.0.show_player(ui, item, changes);
                }
                if small_button(ui, REMOVE, texts.interface("remove")) {
                    changes.push(BenchChange::Take {
                        key: entry.key.clone(),
                        place: entry.place.clone(),
                    });
                }
                if small_button(ui, COPY, texts.interface("duplicate"))
                    && let Some(value) = entry.value()
                {
                    changes.push(BenchChange::Set {
                        key: spot.key.clone(),
                        place: spot.place.field(&free_name(table, name)),
                        value: value.clone(),
                    });
                }
            });
        }
    }
}
