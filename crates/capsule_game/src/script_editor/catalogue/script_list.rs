use capsule_content::definition::DefinitionKind;
use capsule_content::definition::common::DefinitionId;
use capsule_content::layer::DefinitionKey;
use egui::{
    Align, Button, CollapsingHeader, Key, Layout, Response, RichText, ScrollArea, TextEdit, Ui, vec2,
};

use super::{ScriptCatalogue, ScriptEntry};
use crate::interface::InterfaceTexts;
use crate::panel_look::writing_menu;
use crate::script_editor::document::{ScriptDocument, ScriptOwner};
use crate::script_editor::knowledge::KnownScripts;

const ROW_HEIGHT: f32 = 20.0;
const MENU_HEIGHT: f32 = 260.0;
const ADD: &str = "+";
const REMOVE: &str = "\u{d7}";
/// What is before the name of a script that is not saved.
const UNSAVED: &str = "\u{25cf} ";
/// How many screens and minds are told for a script.
const TOLD_USERS: usize = 12;

/// The list of the scripts.
#[derive(Debug, Clone, Default)]
pub struct ScriptList {
    search: String,
    /// Whether the search takes the keys on the next picture.
    takes_keys: bool,
    /// The shared script that the player looks for to add it to the one that is open.
    added: String,
}

/// What the player does with the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListRequest {
    /// Open a script.
    Open(DefinitionKey),
    /// Make a new shared script.
    New,
    /// Give a shared script to the one that is open.
    Use(DefinitionId),
    /// Take back a shared script from the one that is open.
    Leave(DefinitionId),
}

impl ScriptList {
    /// Looks for a script.
    pub const fn look(&mut self) {
        self.takes_keys = true;
    }

    /// Draws the list, `current` being the script that is shown.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        texts: &InterfaceTexts,
        catalogue: &ScriptCatalogue,
        scripts: &KnownScripts,
        current: Option<&ScriptDocument>,
    ) -> Option<ListRequest> {
        let mut request = None;
        let mut enters = false;
        let line = vec2(ui.available_width(), ROW_HEIGHT);
        ui.allocate_ui_with_layout(line, Layout::right_to_left(Align::Center), |ui| {
            let new = ui.button(ADD).on_hover_text(texts.interface("new_script"));
            if new.clicked() {
                request = Some(ListRequest::New);
            }
            let search = TextEdit::singleline(&mut self.search).hint_text(texts.interface("search"));
            let field = ui.add(search.desired_width(f32::INFINITY));
            if std::mem::take(&mut self.takes_keys) {
                field.request_focus();
            }
            enters = field.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
        });
        let wanted = self.search.trim().to_lowercase();
        let is_wanted = |entry: &&ScriptEntry| entry.key.id.as_str().contains(&wanted);
        ScrollArea::vertical()
            .auto_shrink(false)
            .id_salt("scripts")
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                if let Some(current) = current.filter(|_| wanted.is_empty()) {
                    let linked = self.show_linked(ui, texts, catalogue, scripts, current);
                    request = linked.or(request.take());
                }
                for (name, entries) in &catalogue.groups {
                    let found: Vec<_> = entries.iter().filter(is_wanted).collect();
                    if found.is_empty() {
                        continue;
                    }
                    let title = format!("{} ({})", texts.interface(name), found.len());
                    let group = CollapsingHeader::new(RichText::new(title).strong())
                        .id_salt(name)
                        .default_open(true);
                    group.show_unindented(ui, |ui| {
                        for entry in found {
                            let row = show_entry(ui, entry, scripts, current);
                            if row.clicked() || std::mem::take(&mut enters) {
                                request = Some(ListRequest::Open(entry.key.clone()));
                            }
                        }
                    });
                }
            });
        if matches!(request, Some(ListRequest::Open(_))) {
            self.search.clear();
        }
        request
    }

    /// Draws the scripts that go with the one that is open.
    fn show_linked(
        &mut self,
        ui: &mut Ui,
        texts: &InterfaceTexts,
        catalogue: &ScriptCatalogue,
        scripts: &KnownScripts,
        current: &ScriptDocument,
    ) -> Option<ListRequest> {
        let is_user = current.key.kind != DefinitionKind::Script;
        let linked: Vec<DefinitionKey> = if is_user {
            let uses = current.uses().cloned();
            let uses = uses.map(|id| DefinitionKey {
                kind: DefinitionKind::Script,
                id,
            });
            uses.collect()
        } else {
            scripts.users(&current.key).collect()
        };
        let title = texts.interface(if is_user { "uses" } else { "used_by" });
        let title = RichText::new(format!("{title} ({})", linked.len())).strong();
        let mut request = None;
        let group = CollapsingHeader::new(title).id_salt("linked").default_open(true);
        group.show_unindented(ui, |ui| {
            let entries = catalogue.groups.iter().flat_map(|(_, entries)| entries);
            let entries: Vec<_> = entries.filter(|entry| linked.contains(&entry.key)).collect();
            for entry in entries {
                let is_own = is_user && current.added.contains(&entry.key.id);
                ui.horizontal(|ui| {
                    if is_own
                        && ui
                            .small_button(REMOVE)
                            .on_hover_text(texts.interface("delete"))
                            .clicked()
                    {
                        request = Some(ListRequest::Leave(entry.key.id.clone()));
                    }
                    if show_entry(ui, entry, scripts, Some(current)).clicked() {
                        request = Some(ListRequest::Open(entry.key.clone()));
                    }
                });
            }
            if is_user {
                let chosen = self.choose_shared(ui, texts, catalogue, &linked);
                request = chosen.map(ListRequest::Use).or(request.take());
            }
        });
        request
    }

    /// Chooses a shared script for the one that is open.
    fn choose_shared(
        &mut self,
        ui: &mut Ui,
        texts: &InterfaceTexts,
        catalogue: &ScriptCatalogue,
        linked: &[DefinitionKey],
    ) -> Option<DefinitionId> {
        let mut chosen = None;
        writing_menu(ui, &format!("{ADD} {}", texts.interface("add")), |ui| {
            let search = TextEdit::singleline(&mut self.added).hint_text(texts.interface("search"));
            ui.add(search).request_focus();
            let entries = catalogue.groups.iter().flat_map(|(_, entries)| entries);
            let entries = entries.map(|entry| &entry.key).filter(|key| {
                let is_new = key.kind == DefinitionKind::Script && !linked.contains(key);
                is_new && key.id.as_str().contains(self.added.trim())
            });
            let entries: Vec<_> = entries.collect();
            ScrollArea::vertical().max_height(MENU_HEIGHT).show(ui, |ui| {
                for key in entries {
                    if ui.selectable_label(false, key.id.as_str()).clicked() {
                        chosen = Some(key.id.clone());
                        ui.close();
                    }
                }
            });
        });
        if chosen.is_some() {
            self.added.clear();
        }
        chosen
    }
}

/// Draws a line of the list.
fn show_entry(
    ui: &mut Ui,
    entry: &ScriptEntry,
    scripts: &KnownScripts,
    current: Option<&ScriptDocument>,
) -> Response {
    let document = scripts.document(&entry.key);
    let is_unsaved = document.is_some_and(|document| !document.is_saved());
    let mark = if is_unsaved { UNSAVED } else { "" };
    let is_current = current.is_some_and(|current| current.key == entry.key);
    let mut name = RichText::new(format!("{mark}{}", entry.key.id));
    // The colour of the one that is shown is already the one of the choices.
    if entry.owner == ScriptOwner::Receiver && !is_current {
        name = name.color(ui.visuals().warn_fg_color);
    }
    let owner = match &entry.owner {
        ScriptOwner::Game | ScriptOwner::Receiver => "",
        ScriptOwner::Other(owner) => owner,
    };
    let row = Button::selectable(is_current, name)
        .shortcut_text(RichText::new(owner).weak().small())
        .min_size(vec2(ui.available_width(), ROW_HEIGHT))
        .truncate();
    let row = ui.add(row);
    if entry.key.kind != DefinitionKind::Script || !row.hovered() {
        return row;
    }
    let users = scripts.users(&entry.key).take(TOLD_USERS);
    let users: Vec<_> = users.map(|user| user.id.to_string()).collect();
    if users.is_empty() {
        return row;
    }
    row.on_hover_text(users.join("\n"))
}
