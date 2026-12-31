use capsule_modelling::exchange::ImportKind;
use egui::{Align, Button, Color32, FontId, Label, Layout, RichText, Ui};

use super::{BarRoom, BarWidth, ToolBarRequest};
use crate::interface::InterfaceTexts;
use crate::model_editor::files::OpenedQuestion;
use crate::model_editor::viewport::{Shading, ViewportOptions};
use crate::panel_look::{ICON_SIZE, Icon, SaveNotice};

/// Largest width that the name of the model asks for.
const NAME_WIDTH: f32 = 220.0;
/// Largest share of the room that the name of the model has when something else is told.
const LARGEST_NAME: f32 = 0.6;

/// What is above the view: the model, and how it is shown.
#[derive(Debug, Clone, Copy)]
pub struct ToolBar<'a> {
    /// The texts.
    pub texts: &'a InterfaceTexts,
    /// Name of the model.
    pub name: &'a str,
    /// Name of a copy of its file, without its extension.
    pub file: &'a str,
    /// Whether the player works on the geometry of a part.
    pub is_shaping: bool,
    /// Whether something is not written.
    pub is_changed: bool,
    /// Whether the model is not the original one.
    pub is_edited: bool,
    /// What became of the changes the last time they were written.
    pub notice: Option<&'a SaveNotice>,
}

impl ToolBar<'_> {
    /// Draws the bar.
    pub fn show(&self, ui: &mut Ui, options: &mut ViewportOptions) -> Option<ToolBarRequest> {
        let texts = self.texts;
        let mut request = None;
        let room = self.room(ui, options);
        ui.horizontal_centered(|ui| {
            let open = Icon::Open.button(ui).on_hover_text(texts.interface("open"));
            if open.clicked() {
                request = Some(ToolBarRequest::Open);
            }
            let files = ui.menu_button(texts.interface("file"), |ui| self.show_files(ui));
            request = files.inner.flatten().or(request.take());
            let name = RichText::new(self.name).size(ICON_SIZE).strong();
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let save = Button::new(texts.interface("save"));
                let save = save.selected(self.is_changed);
                if ui.add_enabled(self.is_changed, save).clicked() {
                    request = Some(ToolBarRequest::Save);
                }
                ui.separator();
                if room != BarRoom::Narrowest {
                    for (shading, title) in Shading::ALL.into_iter().rev() {
                        ui.selectable_value(&mut options.shading, shading, texts.interface(title));
                    }
                    ui.separator();
                }
                if room == BarRoom::Wide {
                    self.show_toggles(ui, options);
                } else {
                    ui.menu_button(texts.interface("shown"), |ui| {
                        if room == BarRoom::Narrowest {
                            for (shading, title) in Shading::ALL {
                                ui.selectable_value(&mut options.shading, shading, texts.interface(title));
                            }
                            ui.separator();
                        }
                        self.show_toggles(ui, options);
                    });
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    if let Some(notice) = self.notice.filter(|_| !self.is_changed || self.has_failed()) {
                        let notice = RichText::new(notice.text(texts));
                        let notice = if self.has_failed() {
                            notice.color(ui.visuals().error_fg_color)
                        } else {
                            notice.weak()
                        };
                        // The name has the room first.
                        let width = ui.painter().layout_no_wrap(
                            self.name.to_owned(),
                            FontId::proportional(ICON_SIZE),
                            Color32::WHITE,
                        );
                        let width = width.size().x.min(ui.available_width() * LARGEST_NAME);
                        ui.add_sized([width, ui.spacing().interact_size.y], Label::new(name).truncate());
                        ui.add(Label::new(notice).truncate());
                    } else {
                        ui.add(Label::new(name).truncate());
                    }
                });
            });
        });
        request
    }

    /// What goes from the model to other files, and back, and what takes the changes away.
    fn show_files(&self, ui: &mut Ui) -> Option<ToolBarRequest> {
        let import = [
            ("import_piece", OpenedQuestion::Surfaces(ImportKind::Addition)),
            ("import_model", OpenedQuestion::Surfaces(ImportKind::Replacement)),
            ("import_movements", OpenedQuestion::Movements),
        ];
        let export = OpenedQuestion::Export {
            name: self.file.to_owned(),
        };
        let mut question = None;
        let mut show = |ui: &mut Ui, title: &str, asked: OpenedQuestion| {
            if ui.button(self.texts.interface(title)).clicked() {
                ui.close();
                question = Some(asked);
            }
        };
        for (title, asked) in import {
            show(ui, title, asked);
        }
        ui.separator();
        show(ui, "export_model", export);
        ui.separator();
        let restore = Button::new(self.texts.interface("original_model"));
        if ui.add_enabled(self.is_edited, restore).clicked() {
            ui.close();
            return Some(ToolBarRequest::Restore);
        }
        question.map(ToolBarRequest::Ask)
    }

    /// How much of the bar fits in the window, the name of the model being there.
    fn room(&self, ui: &Ui, options: &mut ViewportOptions) -> BarRoom {
        let texts = self.texts;
        let name = ui.painter().layout_no_wrap(
            self.name.to_owned(),
            FontId::proportional(ICON_SIZE),
            Color32::WHITE,
        );
        let titles = |titles: &[&'static str]| -> Vec<&str> {
            let titles = titles.iter();
            titles.map(|title| texts.interface(title)).collect()
        };
        let toggles = self.toggles(options).map(|(_, title)| title);
        let toggles = titles(&toggles.collect::<Vec<_>>());
        let least = BarWidth::new(ui)
            .with_icons(1)
            .with(name.size().x.min(NAME_WIDTH))
            .with_titles(ui, titles(&["file", "save"]))
            .with_separators(2)
            .with_titles(ui, titles(&Shading::ALL.map(|(_, title)| title)));
        let is_there_room = |width: BarWidth| width.total <= ui.available_width();
        if is_there_room(least.with_titles(ui, toggles)) {
            BarRoom::Wide
        } else if is_there_room(least.with_titles(ui, titles(&["shown"]))) {
            BarRoom::Narrow
        } else {
            BarRoom::Narrowest
        }
    }

    /// What is seen or not, with the name of its text.
    fn toggles<'a>(
        &self,
        options: &'a mut ViewportOptions,
    ) -> impl Iterator<Item = (&'a mut bool, &'static str)> + use<'a> {
        let toggles = [
            (&mut options.shows_weights, "weights"),
            (&mut options.shows_image, "image"),
            (&mut options.shows_floor, "floor"),
            (&mut options.shows_bones, "bones"),
            (&mut options.shows_wire, "edges"),
        ];
        // The two first ones are about the geometry.
        let hidden = if self.is_shaping { 0 } else { 2 };
        toggles.into_iter().skip(hidden)
    }

    fn show_toggles(&self, ui: &mut Ui, options: &mut ViewportOptions) {
        for (is_on, title) in self.toggles(options) {
            ui.toggle_value(is_on, self.texts.interface(title));
        }
    }

    const fn has_failed(&self) -> bool {
        matches!(self.notice, Some(SaveNotice::Failed(_)))
    }
}
