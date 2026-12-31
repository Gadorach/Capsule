use capsule_script::editing::Selection;
use egui::text::{CCursor, CCursorRange, CharIndex};
use egui::text_selection::text_cursor_state::byte_index_from_char_index;
use egui::{Context, Id, TextEdit};

/// What is selected in the text of a script, as the interface knows it.
#[derive(Debug, Clone, Copy)]
pub struct Caret;

impl Caret {
    /// What the interface has selected in a text, in bytes.
    pub fn read(text: &str, range: CCursorRange) -> Selection {
        let position = |cursor: CCursor| byte_index_from_char_index(text, cursor.index).0;
        Selection {
            anchor: position(range.secondary),
            cursor: position(range.primary),
        }
    }

    /// Selects something in the text the interface knows by a name.
    pub fn select(context: &Context, id: Id, text: &str, selection: Selection) {
        let mut state = TextEdit::load_state(context, id).unwrap_or_default();
        state.cursor.set_char_range(Some(Self::range(text, selection)));
        state.store(context, id);
    }

    /// Remembers a text as it is before a change, so that the change can be undone.
    pub fn remember(context: &Context, id: Id, text: &str, selection: Selection) {
        let mut state = TextEdit::load_state(context, id).unwrap_or_default();
        let mut undoer = state.undoer();
        undoer.add_undo(&(Self::range(text, selection), text.to_owned()));
        state.set_undoer(undoer);
        state.store(context, id);
    }

    fn range(text: &str, selection: Selection) -> CCursorRange {
        let cursor = |position: usize| {
            let before = text.get(..position).unwrap_or(text);
            CCursor::new(CharIndex(before.chars().count()))
        };
        CCursorRange {
            primary: cursor(selection.cursor),
            secondary: cursor(selection.anchor),
            h_pos: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_and_bytes_are_told_apart() {
        let text = "été = 1";
        let selection = Selection {
            anchor: text.len(),
            cursor: "été".len(),
        };
        let range = Caret::range(text, selection);
        assert_eq!((range.primary.index.0, range.secondary.index.0), (3, 7));
        assert_eq!(Caret::read(text, range), selection);
    }
}
