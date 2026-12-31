use egui::{AsIdSalt, ComboBox, Id, PopupCloseBehavior, ScrollArea, TextEdit, TextStyle, Ui};

const LIST_HEIGHT: f32 = 300.0;
const LIST_WIDTH: f32 = 300.0;
/// Fewest things among which the player can search.
const FEWEST_SEARCHED: usize = 10;

/// Things the player chooses among, each one with what is read of it.
#[derive(Debug, Clone, Copy)]
pub struct SearchedChoice<'a, Value> {
    /// The things.
    pub options: &'a [(Value, String)],
    /// What is written in the empty field that searches among them.
    pub hint: &'a str,
}

impl<Value: Clone + PartialEq> SearchedChoice<'_, Value> {
    /// Draws a button that has what is chosen and that opens the list, and gives another thing once it is chosen.
    pub fn button(
        &self,
        ui: &mut Ui,
        salt: impl AsIdSalt,
        width: f32,
        current: Option<&Value>,
    ) -> Option<Value> {
        let known = self.options.iter().find(|(value, _)| Some(value) == current);
        let id = ui.make_persistent_id(&salt);
        let list = ComboBox::from_id_salt(salt)
            .width(width)
            .height(LIST_HEIGHT)
            .selected_text(known.map_or("", |(_, label)| label))
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .truncate();
        list.show_ui(ui, |ui| self.list(ui, id, current)).inner?
    }

    /// Draws the list, and gives what the player chooses there.
    pub fn list(&self, ui: &mut Ui, id: Id, current: Option<&Value>) -> Option<Value> {
        ui.set_width(LIST_WIDTH.min(ui.ctx().content_rect().width() / 2.0));
        let mut searched = String::new();
        if self.options.len() >= FEWEST_SEARCHED {
            let kept = id.with("searched");
            searched = ui.data_mut(|data| data.get_temp(kept)).unwrap_or_default();
            let field = TextEdit::singleline(&mut searched).hint_text(self.hint);
            ui.add(field.desired_width(f32::INFINITY));
            ui.data_mut(|data| data.insert_temp(kept, searched.clone()));
        }
        let found = found(self.options, &searched);
        let height = ui.text_style_height(&TextStyle::Button) + ui.spacing().button_padding.y * 2.0;
        let mut chosen = None;
        let list = ScrollArea::vertical()
            .max_height(LIST_HEIGHT)
            .auto_shrink([false, true]);
        list.show_rows(ui, height, found.len(), |ui, rows| {
            for (value, label) in found.get(rows).unwrap_or_default() {
                if ui.selectable_label(Some(value) == current, label).clicked() {
                    chosen = Some(value.clone());
                }
            }
        });
        if chosen.is_some() {
            ui.close();
        }
        chosen
    }
}

/// The things in which something is written, whatever its capitals are.
fn found<'a, Value>(options: &'a [(Value, String)], searched: &str) -> Vec<&'a (Value, String)> {
    let searched = searched.trim().to_lowercase();
    let options = options.iter();
    options
        .filter(|(_, label)| label.to_lowercase().contains(&searched))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn things_are_found_whatever_their_capitals_are() {
        let options = [(1, "Main menu".to_owned()), (2, "Garage".to_owned())];
        let numbers = |searched: &str| {
            found(&options, searched)
                .iter()
                .map(|(value, _)| *value)
                .collect::<Vec<_>>()
        };
        assert_eq!(numbers(" MENU"), [1]);
        assert_eq!(numbers(""), [1, 2]);
        assert_eq!(numbers("versus"), [0; 0]);
    }
}
