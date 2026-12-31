use std::ops::Range;

use capsule_model::text::MarkedText;
use egui::text::CCursorRange;
use egui::text_edit::TextEditState;
use egui::{Id, RichText, TextBuffer, TextEdit, TextStyle, Ui};

use super::LetterColours;
use crate::interface::InterfaceTexts;

/// Width that the button of the colours takes beside the text.
const COLOURS_WIDTH: f32 = 34.0;
const COLOURS: &str = "A";

/// What is selected in a field, as long as the player writes in it.
#[derive(Debug, Clone, Copy, Default)]
struct Selection(Option<CCursorRange>);

impl Selection {
    /// The letters that are selected, if there are some.
    fn letters(self) -> Option<Range<usize>> {
        let letters = self.0?.as_sorted_char_range();
        let letters = letters.start.0..letters.end.0;
        (!letters.is_empty()).then_some(letters)
    }
}

/// A text of the game that is shown and changed with the colours of its letters.
#[derive(Debug, Clone, Copy)]
pub struct MarkedField<'a> {
    /// The colours that they can have.
    pub colours: LetterColours<'a>,
    /// The texts of the editor.
    pub texts: &'a InterfaceTexts,
    /// Width of the line.
    pub width: f32,
}

impl MarkedField<'_> {
    /// Draws the text, and tells whether the player changes what is written.
    pub fn show(&self, ui: &mut Ui, id: Id, written: &mut String) -> bool {
        let mut text = MarkedText::read(written);
        let is_edited = self.show_text(ui, id, &mut text);
        let is_painted = self.show_colours(ui, id, &mut text);
        if is_edited || is_painted {
            *written = text.write();
        }
        is_edited || is_painted
    }

    fn show_text(&self, ui: &mut Ui, id: Id, text: &mut MarkedText) -> bool {
        if let Some(mut state) = TextEditState::load(ui.ctx(), id) {
            // Nothing is selected any more once the player goes to the colours.
            if ui.memory(|memory| memory.has_focus(id)) {
                let selected = state.cursor.char_range();
                ui.data_mut(|data| data.insert_temp(id, Selection(selected)));
            }
            // The steps of the field only have letters: those of the definition also have their colours.
            state.clear_undoer();
            state.store(ui.ctx(), id);
        }
        let font = TextStyle::Body.resolve(ui.style());
        let usual = ui.visuals().text_color();
        let marked = text.clone();
        let mut layouter = |ui: &Ui, plain: &dyn TextBuffer, width: f32| {
            let mut shown = marked.clone();
            shown.follow(plain.as_str().to_owned());
            let mut job = self.colours.job(&shown, &font, usual);
            job.wrap.max_width = width;
            ui.fonts_mut(|fonts| fonts.layout_job(job))
        };
        let mut plain = text.plain().to_owned();
        let field = TextEdit::multiline(&mut plain)
            .id(id)
            .desired_rows(text.plain().lines().count().max(1))
            .desired_width(self.width - COLOURS_WIDTH)
            .layouter(&mut layouter);
        let is_changed = ui.add(field).changed();
        if is_changed {
            text.follow(plain);
        }
        is_changed
    }

    /// Draws the button that opens the colours, which paint what is selected, or everything when nothing is.
    fn show_colours(&self, ui: &mut Ui, id: Id, text: &mut MarkedText) -> bool {
        let button = ui.menu_button(RichText::new(COLOURS).underline(), |ui| {
            self.colours.show(ui, self.texts)
        });
        let taken = button.inner.flatten();
        button
            .response
            .on_hover_text(self.texts.interface("letter_colour"));
        let Some(colour) = taken else {
            return false;
        };
        let selection = ui.data(|data| data.get_temp::<Selection>(id)).unwrap_or_default();
        let letters = selection.letters().unwrap_or(0..text.plain().chars().count());
        text.paint(letters, colour);
        if let Some(mut state) = TextEditState::load(ui.ctx(), id) {
            state.cursor.set_char_range(selection.0);
            state.store(ui.ctx(), id);
        }
        ui.memory_mut(|memory| memory.request_focus(id));
        true
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use capsule_content::definition::{LetterColour, PaletteDefinition};
    use egui::text::CCursor;
    use egui::{Context, Event, Key, Modifiers, RawInput};

    use super::*;

    const NAMED: &str = "Je suis {colour 0}G Rouge{colour} !";

    /// What is written once some letters are selected, and the events of the pictures that follow.
    fn written_after(selected: Range<usize>, pictures: Vec<Vec<Event>>) -> String {
        let palette = PaletteDefinition {
            colours: vec![LetterColour {
                inside: [0.0, 0.0, 1.0],
                outline: [1.0; 3],
            }],
        };
        let texts = InterfaceTexts::new(BTreeMap::new(), vec!["fr".to_owned()]);
        let context = Context::default();
        let id = Id::unique("field");
        let mut written = NAMED.to_owned();
        let mut draw = |events| {
            let input = RawInput {
                events,
                ..RawInput::default()
            };
            let field = MarkedField {
                colours: LetterColours(&palette),
                texts: &texts,
                width: 400.0,
            };
            let mut output = context.run_ui(input, |ui| {
                field.show(ui, id, &mut written);
            });
            output.textures_delta.clear();
        };
        context.memory_mut(|memory| memory.request_focus(id));
        draw(Vec::new());
        let mut state = TextEditState::load(&context, id).expect("the field is shown");
        let ends = [selected.start, selected.end].map(CCursor::new);
        let range = CCursorRange::two(ends[0], ends[1]);
        state.cursor.set_char_range(Some(range));
        state.store(&context, id);
        pictures.into_iter().for_each(draw);
        written
    }

    #[test]
    fn a_name_that_is_written_again_keeps_its_colour() {
        let bleu = vec![vec![Event::Text("Bleu".to_owned())]];
        assert_eq!(written_after(10..15, bleu), "Je suis {colour 0}G Bleu{colour} !");
        let other = vec![vec![Event::Text("Tom".to_owned())]];
        assert_eq!(written_after(8..15, other), "Je suis {colour 0}Tom{colour} !");
    }

    #[test]
    fn a_cursor_alone_selects_nothing() {
        let selected = |start, end| {
            let ends = [start, end].map(CCursor::new);
            Selection(Some(CCursorRange::two(ends[0], ends[1]))).letters()
        };
        assert_eq!(selected(4, 9), Some(4..9));
        assert_eq!(selected(9, 4), Some(4..9));
        assert_eq!(selected(4, 4), None);
        assert_eq!(Selection::default().letters(), None);
    }

    #[test]
    fn the_field_leaves_the_steps_to_the_definition() {
        let undo = |key| Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::COMMAND,
        };
        let pictures = vec![vec![Event::Text("Bleu".to_owned())], vec![undo(Key::Z)]];
        assert_eq!(
            written_after(10..15, pictures),
            "Je suis {colour 0}G Bleu{colour} !"
        );
    }
}
