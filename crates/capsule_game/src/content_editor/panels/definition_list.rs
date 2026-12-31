use std::rc::Rc;

use capsule_authoring::bench::DefinitionState;
use capsule_content::definition::DefinitionKind;
use capsule_content::layer::DefinitionKey;
use egui::{Button, ComboBox, RichText, ScrollArea, TextEdit, Ui, vec2};

use crate::content_editor::choices::ValueNames;

const ROW_HEIGHT: f32 = 24.0;
const LIST_HEIGHT: f32 = 420.0;
const ADD: &str = "+";

/// The definitions of a kind, and the choice of one of them.
#[derive(Debug, Clone)]
pub struct DefinitionList {
    /// The kind.
    pub kind: DefinitionKind,
    search: String,
    /// Whether only those that the mod changes are shown.
    shows_own: bool,
    /// The definitions of the kind with their names, and what they were made of.
    entries: Option<(DefinitionKind, u64, Rc<[Entry]>)>,
}

/// A line of the list.
#[derive(Debug, Clone)]
struct Entry {
    key: DefinitionKey,
    name: String,
    state: DefinitionState,
}

/// What the player does with the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListRequest {
    /// Shows a definition.
    Open(DefinitionKey),
    /// Makes a new one.
    New,
}

impl DefinitionList {
    /// The list of a kind.
    pub const fn of(kind: DefinitionKind) -> Self {
        Self {
            kind,
            search: String::new(),
            shows_own: false,
            entries: None,
        }
    }

    /// Draws the list, `kinds` being those that have a form.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        names: ValueNames,
        kinds: &[DefinitionKind],
        current: Option<&DefinitionKey>,
    ) -> Option<ListRequest> {
        let texts = names.texts;
        let mut request = None;
        ui.horizontal(|ui| {
            let width = ui.available_width() - ROW_HEIGHT - ui.spacing().item_spacing.x * 2.0;
            let choice = ComboBox::from_id_salt("kind")
                .width(width)
                .height(LIST_HEIGHT)
                .selected_text(RichText::new(names.kind(self.kind)).strong());
            choice.show_ui(ui, |ui| {
                for kind in kinds {
                    ui.selectable_value(&mut self.kind, *kind, names.kind(*kind));
                }
                ui.separator();
                for kind in DefinitionKind::ALL
                    .into_iter()
                    .filter(|kind| !kinds.contains(kind))
                {
                    ui.selectable_value(&mut self.kind, kind, RichText::new(names.kind(kind)).weak());
                }
            });
            let new = Button::new(ADD).min_size(vec2(ROW_HEIGHT, 0.0));
            if ui.add(new).on_hover_text(texts.interface("new")).clicked() {
                request = Some(ListRequest::New);
            }
        });
        ui.horizontal(|ui| {
            let own = ui.selectable_label(self.shows_own, texts.interface("my_mod"));
            self.shows_own ^= own.clicked();
            let search = TextEdit::singleline(&mut self.search).hint_text(texts.interface("search"));
            ui.add(search.desired_width(f32::INFINITY));
        });
        let entries = self.entries(names);
        let wanted = self.search.to_lowercase();
        let found = entries.iter().filter(|entry| {
            let is_own = entry.state != DefinitionState::Untouched;
            let is_wanted =
                entry.name.to_lowercase().contains(&wanted) || entry.key.id.as_str().contains(&wanted);
            is_wanted && (is_own || !self.shows_own)
        });
        let found: Vec<_> = found.collect();
        let list = ScrollArea::vertical().auto_shrink(false).id_salt("definitions");
        list.show_rows(ui, ROW_HEIGHT, found.len(), |ui, rows| {
            for entry in found.get(rows).unwrap_or_default() {
                let is_shown = current == Some(&entry.key);
                let mut name = RichText::new(&entry.name);
                name = match entry.state {
                    DefinitionState::Untouched => name,
                    // The row of the one that is shown already has the colour of the changes.
                    DefinitionState::Changed | DefinitionState::Added if is_shown => name.strong(),
                    DefinitionState::Changed | DefinitionState::Added => {
                        name.color(ui.visuals().warn_fg_color)
                    }
                    DefinitionState::Removed => name.strikethrough().weak(),
                };
                let id = entry.key.id.as_str();
                let detail = if entry.name == id { "" } else { id };
                let row = Button::selectable(is_shown, name)
                    .shortcut_text(RichText::new(detail).weak().small())
                    .min_size(vec2(ui.available_width(), ROW_HEIGHT))
                    .truncate();
                if ui.add(row).clicked() {
                    request = Some(ListRequest::Open(entry.key.clone()));
                }
            }
        });
        request
    }

    fn entries(&mut self, names: ValueNames) -> Rc<[Entry]> {
        let bench = names.bench;
        let current = (self.kind, bench.revision());
        if let Some((kind, revision, entries)) = &self.entries
            && (*kind, *revision) == current
        {
            return Rc::clone(entries);
        }
        let below = bench.below().definitions().keys();
        let added = bench.draft().definitions.keys();
        let added = added.filter(|key| !bench.below().definitions().contains_key(*key));
        let keys = below.chain(added).filter(|key| key.kind == self.kind);
        let mut entries: Vec<_> = keys
            .map(|key| Entry {
                name: names.definition(key),
                state: bench.state(key),
                key: key.clone(),
            })
            .collect();
        entries.sort_by(|one, other| one.key.id.cmp(&other.key.id));
        let entries: Rc<[Entry]> = entries.into();
        self.entries = Some((current.0, current.1, Rc::clone(&entries)));
        entries
    }
}
