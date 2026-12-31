use egui::Ui;

use super::KnownThings;
use crate::interface::InterfaceTexts;
use crate::panel_look::SearchedChoice;

/// Width of the buttons that open a list.
pub(super) const LIST_BUTTON_WIDTH: f32 = 150.0;

/// What every panel of the contents needs.
#[derive(Debug, Clone, Copy)]
pub struct ContentsTools<'a> {
    /// The texts.
    pub texts: &'a InterfaceTexts,
    /// What the player chooses among.
    pub things: &'a KnownThings,
}

impl ContentsTools<'_> {
    /// Draws a line of a grid of two columns.
    pub(super) fn line<T>(&self, ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui) -> T) -> T {
        ui.label(self.texts.interface(title));
        let line = ui.horizontal_wrapped(add).inner;
        ui.end_row();
        line
    }

    /// Lets the player choose another value, and tells whether they have.
    pub(super) fn choose<Value: Clone + PartialEq>(
        &self,
        ui: &mut Ui,
        salt: &str,
        options: &[(Value, String)],
        value: &mut Value,
    ) -> bool {
        let list = SearchedChoice {
            options,
            hint: self.texts.interface("search"),
        };
        let chosen = list.button(ui, salt, LIST_BUTTON_WIDTH, Some(value));
        let is_other = chosen.as_ref().is_some_and(|chosen| chosen != value);
        if let Some(chosen) = chosen {
            *value = chosen;
        }
        is_other
    }

    /// Lets the player write another name, and gives it once it is written.
    pub fn show_name(&self, ui: &mut Ui, name: &str) -> Option<String> {
        let id = ui.scope_id().with(("name", name));
        let kept = ui.data(|data| data.get_temp::<String>(id));
        let mut written = kept.unwrap_or_else(|| name.to_owned());
        let field = ui.horizontal(|ui| {
            ui.label(self.texts.interface("name"));
            ui.text_edit_singleline(&mut written)
        });
        let field = field.inner;
        if !field.lost_focus() {
            ui.data_mut(|data| data.insert_temp(id, written));
            return None;
        }
        ui.data_mut(|data| data.remove_temp::<String>(id));
        let written = written.trim();
        (written != name && !written.is_empty()).then(|| written.to_owned())
    }
}
