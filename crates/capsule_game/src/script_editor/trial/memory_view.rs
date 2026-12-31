use egui::{CollapsingHeader, RichText, ScrollArea, Ui};
use rhai::{Array, Dynamic, Map};

use crate::interface::InterfaceTexts;

/// Longest text that is told, in letters.
const LONGEST_TEXT: usize = 80;
const CUT: char = '\u{2026}';

/// Shows what a screen remembers.
#[derive(Debug, Clone, Copy)]
pub struct MemoryView<'a> {
    /// The texts of the editor.
    pub texts: &'a InterfaceTexts,
    /// What its script calls `this`, if there is a screen.
    pub memory: Option<&'a Dynamic>,
}

impl MemoryView<'_> {
    /// Draws the values, those that have others being closed at first.
    pub fn show(&self, ui: &mut Ui) {
        let fields = self.memory.and_then(|memory| memory.read_lock::<Map>());
        let Some(fields) = fields.filter(|fields| !fields.is_empty()) else {
            ui.weak(self.texts.interface("nothing"));
            return;
        };
        ScrollArea::both()
            .auto_shrink(false)
            .id_salt("memory")
            .show(ui, |ui| {
                for (name, value) in fields.iter() {
                    show_value(ui, name, value);
                }
            });
    }
}

fn show_value(ui: &mut Ui, name: &str, value: &Dynamic) {
    if let Some(fields) = value.read_lock::<Map>().filter(|fields| !fields.is_empty()) {
        show_group(ui, name, fields.len(), |ui| {
            for (name, value) in fields.iter() {
                show_value(ui, name, value);
            }
        });
    } else if let Some(values) = value.read_lock::<Array>().filter(|values| !values.is_empty()) {
        show_group(ui, name, values.len(), |ui| {
            for (position, value) in values.iter().enumerate() {
                show_value(ui, &position.to_string(), value);
            }
        });
    } else {
        ui.horizontal(|ui| {
            ui.monospace(RichText::new(name).strong());
            ui.monospace(told(value));
        });
    }
}

/// Draws a value that has others, which are only read while they are seen.
fn show_group(ui: &mut Ui, name: &str, count: usize, content: impl FnOnce(&mut Ui)) {
    let title = RichText::new(format!("{name} ({count})")).monospace();
    CollapsingHeader::new(title).id_salt(name).show(ui, content);
}

/// A value as the player reads it, those of the game being told by their types.
fn told(value: &Dynamic) -> String {
    let is_plain = value.is_unit()
        || value.is_bool()
        || value.is_int()
        || value.is_float()
        || value.is_string()
        || value.is_char()
        || value.is_map()
        || value.is_array();
    if !is_plain {
        let name = value.type_name();
        return name.rsplit("::").next().unwrap_or(name).to_owned();
    }
    let text = format!("{value:?}");
    let mut letters = text.char_indices().skip(LONGEST_TEXT);
    match letters.next() {
        Some((end, _)) => format!("{}{CUT}", &text[..end]),
        None => text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone)]
    struct Own;

    #[test]
    fn a_value_is_told_as_it_is_written() {
        assert_eq!(told(&Dynamic::from("a")), "\"a\"");
        assert_eq!(told(&Dynamic::from(3_i64)), "3");
        assert_eq!(told(&Dynamic::UNIT), "()");
        assert_eq!(
            told(&Dynamic::from("a".repeat(200))).chars().count(),
            LONGEST_TEXT + 1
        );
        assert_eq!(told(&Dynamic::from(Own)), "Own");
    }
}
