use egui::{
    Align, Button, CentralPanel, Id, Key, Label, Layout, Modal, RichText, ScrollArea, TextEdit, Ui, vec2,
};

use super::{CatalogueChoice, CatalogueOutcome, ModelCatalogue, ModelEntry, ModelKind};
use crate::interface::InterfaceTexts;
use crate::panel_look::PanelStyle;

const SIZE: [f32; 2] = [640.0, 460.0];
const KINDS_WIDTH: f32 = 130.0;
const ROW_HEIGHT: f32 = 24.0;
const TITLE_SIZE: f32 = 18.0;
/// Lines under the list.
const LINES_BELOW: f32 = 2.5;

/// What the list is about.
#[derive(Debug, Clone, Copy)]
pub struct CatalogueContent<'a> {
    /// The texts.
    pub texts: &'a InterfaceTexts,
    /// The models.
    pub catalogue: &'a ModelCatalogue,
    /// Why the last model could not be opened or added.
    pub failure: Option<&'a str>,
}

/// The list of the models.
#[derive(Debug, Clone)]
pub struct CataloguePanel {
    kind: ModelKind,
    search: String,
    selected: Option<CatalogueChoice>,
    /// Whether the search takes the keys on the next picture.
    takes_keys: bool,
}

impl Default for CataloguePanel {
    fn default() -> Self {
        Self {
            kind: ModelKind::Borg,
            search: String::new(),
            selected: None,
            takes_keys: true,
        }
    }
}

impl CataloguePanel {
    /// The list on a model.
    pub fn on(kind: ModelKind, choice: CatalogueChoice) -> Self {
        Self {
            kind,
            selected: Some(choice),
            ..Self::default()
        }
    }

    /// Draws the list over a model, and gives what the player does with it.
    pub fn show_over(&mut self, ui: &Ui, content: CatalogueContent) -> Option<CatalogueOutcome> {
        let modal = Modal::new(Id::unique("models")).frame(PanelStyle::frame().corner_radius(6.0));
        let response = modal.show(ui.ctx(), |ui| {
            ui.set_min_size(SIZE.into());
            ui.set_max_size(SIZE.into());
            let outcome = self.show_parts(ui, content);
            let leave = ui.button(content.texts.interface("close"));
            outcome.or(leave.clicked().then_some(CatalogueOutcome::Leave))
        });
        let is_left = response.should_close().then_some(CatalogueOutcome::Leave);
        response.inner.or(is_left)
    }

    /// Draws the list where there is no model yet, and gives what the player does with it.
    pub fn show_alone(&mut self, ui: &mut Ui, content: CatalogueContent) -> Option<CatalogueOutcome> {
        let panel = CentralPanel::default().frame(PanelStyle::frame());
        panel.show(ui, |ui| self.show_parts(ui, content)).inner
    }

    fn show_parts(&mut self, ui: &mut Ui, content: CatalogueContent) -> Option<CatalogueOutcome> {
        let CatalogueContent { texts, catalogue, .. } = content;
        ui.label(
            RichText::new(texts.interface("choose_model"))
                .size(TITLE_SIZE)
                .strong(),
        );
        let search = TextEdit::singleline(&mut self.search).hint_text(texts.interface("search"));
        let search = ui.add(search.desired_width(f32::INFINITY));
        if std::mem::take(&mut self.takes_keys) {
            search.request_focus();
        }
        let height = ui.available_height() - ROW_HEIGHT * LINES_BELOW;
        // What separates the lists takes all the height there is.
        let lists = vec2(ui.available_width(), height);
        ui.allocate_ui_with_layout(lists, Layout::left_to_right(Align::TOP), |ui| {
            ui.vertical(|ui| {
                ui.set_width(KINDS_WIDTH);
                self.show_kinds(ui, texts, catalogue);
            });
            ui.separator();
            ui.vertical(|ui| self.show_list(ui, catalogue)).inner
        })
        .inner
        .or_else(|| self.show_choice(ui, content))
    }

    fn show_kinds(&mut self, ui: &mut Ui, texts: &InterfaceTexts, catalogue: &ModelCatalogue) {
        for kind in ModelKind::ALL {
            let count = catalogue.found(kind, &self.search).count();
            let is_there = self.kind == kind;
            let button = Button::selectable(is_there, texts.interface(kind.title()))
                .shortcut_text(count.to_string())
                .min_size(vec2(KINDS_WIDTH, ROW_HEIGHT));
            if ui.add_enabled(count > 0 || is_there, button).clicked() {
                self.kind = kind;
            }
        }
    }

    fn show_list(&mut self, ui: &mut Ui, catalogue: &ModelCatalogue) -> Option<CatalogueOutcome> {
        let entries: Vec<_> = catalogue.found(self.kind, &self.search).collect();
        let is_chosen = ui.input(|input| input.key_pressed(Key::Enter));
        let current = self.selected;
        let is_listed = |choice: CatalogueChoice| entries.iter().any(|(entry, _)| *entry == choice.entry);
        self.selected = current.filter(|choice| is_listed(*choice)).or_else(|| {
            let (entry, _) = entries.first()?;
            Some(CatalogueChoice {
                entry: *entry,
                variant: 0,
            })
        });
        let mut opened = self.selected.filter(|_| is_chosen);
        let list = ScrollArea::vertical().auto_shrink(false).id_salt("models");
        list.show_rows(ui, ROW_HEIGHT, entries.len(), |ui, range| {
            for (position, entry) in entries.get(range).unwrap_or_default() {
                let choice = CatalogueChoice {
                    entry: *position,
                    variant: 0,
                };
                let is_selected = self.selected.is_some_and(|selected| selected.entry == *position);
                let row = ui.horizontal(|ui| show_entry(ui, entry, is_selected)).inner;
                if row.clicked() {
                    self.selected = Some(choice);
                }
                if row.double_clicked() {
                    opened = Some(choice);
                }
            }
        });
        opened.map(CatalogueOutcome::Open)
    }

    /// The colours of the model that is selected, what opens it, and what adds another one.
    fn show_choice(
        &mut self,
        ui: &mut Ui,
        CatalogueContent {
            texts,
            catalogue,
            failure,
        }: CatalogueContent,
    ) -> Option<CatalogueOutcome> {
        let mut outcome = None;
        let row = vec2(ui.available_width(), ROW_HEIGHT);
        ui.allocate_ui_with_layout(row, Layout::right_to_left(Align::Center), |ui| {
            if ui.button(texts.interface("import")).clicked() {
                outcome = Some(CatalogueOutcome::Import);
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                if let Some(choice) = &mut self.selected {
                    let open = RichText::new(texts.interface("open")).strong();
                    if ui.button(open).clicked() {
                        outcome = Some(CatalogueOutcome::Open(*choice));
                    }
                    let entry = catalogue.entries.get(choice.entry);
                    let variants = entry.map_or(&[][..], |entry| &entry.variants);
                    for (position, variant) in variants.iter().enumerate() {
                        if let Some(colour) = &variant.colour {
                            ui.selectable_value(&mut choice.variant, position, colour);
                        }
                    }
                }
                if let Some(failure) = failure {
                    let failure = RichText::new(failure).color(ui.visuals().error_fg_color);
                    ui.add(Label::new(failure).truncate());
                }
            });
        });
        outcome
    }
}

/// A line of the list.
fn show_entry(ui: &mut Ui, entry: &ModelEntry, is_selected: bool) -> egui::Response {
    let width = ui.available_width();
    let file = entry.variants.first().map(|variant| variant.file_name());
    let detail = file.filter(|file| *file != entry.name).unwrap_or_default();
    let button = Button::selectable(is_selected, RichText::new(&entry.name))
        .shortcut_text(RichText::new(format!("{}  {detail}", entry.detail)).weak())
        .truncate();
    ui.add(button.min_size(vec2(width, ROW_HEIGHT)))
}
