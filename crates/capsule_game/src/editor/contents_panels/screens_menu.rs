use capsule_content::definition::common::DefinitionId;
use egui::{Button, ScrollArea, TextEdit, Ui};

use super::ContentsTools;
use crate::panel_look::writing_menu;

const WIDTH: f32 = 280.0;
const LIST_HEIGHT: f32 = 340.0;

/// The list of the screens, and what makes others.
#[derive(Debug, Clone, Default)]
pub struct ScreensMenu {
    /// What the names have to have.
    searched: String,
    /// Name of the next screen.
    name: String,
}

/// What the player asks the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScreensRequest {
    /// Go to a screen.
    Open(DefinitionId),
    /// Make an empty screen of this name.
    New(String),
    /// Make a copy of the screen that is there, of this name.
    Copy(String),
}

impl ScreensMenu {
    /// Draws the button that opens the list.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        tools: &ContentsTools,
        current: &DefinitionId,
    ) -> Option<ScreensRequest> {
        let title = tools
            .things
            .screen(current)
            .map_or(current.as_str(), |screen| &screen.label);
        writing_menu(ui, title, |ui| {
            ui.set_width(WIDTH.min(ui.ctx().content_rect().width() / 2.0));
            let request = self.show_new(ui, tools, current);
            ui.separator();
            let request = self.show_list(ui, tools, current).or(request);
            if request.is_some() {
                ui.close();
            }
            request
        })
        .flatten()
    }

    fn show_new(
        &mut self,
        ui: &mut Ui,
        tools: &ContentsTools,
        current: &DefinitionId,
    ) -> Option<ScreensRequest> {
        let texts = tools.texts;
        let name = TextEdit::singleline(&mut self.name).hint_text(texts.interface("name"));
        ui.add(name.desired_width(f32::INFINITY));
        let is_named = !self.name.trim().is_empty();
        let opens_alone = tools
            .things
            .screen(current)
            .is_some_and(|screen| !screen.preview.needs_game);
        ui.horizontal(|ui| {
            let button = |title| Button::new(texts.interface(title));
            let is_new = ui.add_enabled(is_named, button("new_screen")).clicked();
            let is_copy = ui
                .add_enabled(is_named && opens_alone, button("copy_screen"))
                .clicked();
            if !is_new && !is_copy {
                return None;
            }
            let name = std::mem::take(&mut self.name).trim().to_owned();
            Some(if is_new {
                ScreensRequest::New(name)
            } else {
                ScreensRequest::Copy(name)
            })
        })
        .inner
    }

    /// Draws the screens, those that need a game being impossible to open alone.
    fn show_list(
        &mut self,
        ui: &mut Ui,
        tools: &ContentsTools,
        current: &DefinitionId,
    ) -> Option<ScreensRequest> {
        let texts = tools.texts;
        let search = TextEdit::singleline(&mut self.searched).hint_text(texts.interface("search"));
        ui.add(search.desired_width(f32::INFINITY));
        let searched = self.searched.trim().to_lowercase();
        let mut chosen = None;
        ScrollArea::vertical().max_height(LIST_HEIGHT).show(ui, |ui| {
            for screen in &tools.things.screens {
                let is_found =
                    screen.label.to_lowercase().contains(&searched) || screen.id.as_str().contains(&searched);
                if !is_found {
                    continue;
                }
                let needs_game = screen.preview.needs_game;
                let label = if needs_game {
                    format!("{} ({})", screen.label, texts.interface("needs_game"))
                } else {
                    screen.label.clone()
                };
                let is_there = screen.id == *current;
                let line = ui.add_enabled(!needs_game || is_there, Button::selectable(is_there, label));
                if line.on_hover_text(screen.id.as_str()).clicked() && !is_there {
                    chosen = Some(ScreensRequest::Open(screen.id.clone()));
                }
            }
        });
        chosen
    }
}
