use capsule_script::completion::{Completer, Spot, SpotPlace, Suggestion, SuggestionKind};
use capsule_script::editing::{Selection, TextChange};
use capsule_script::help::FunctionUse;
use capsule_script::source::WordKind;
use egui::{
    Align, Align2, Area, Button, Color32, Context, CornerRadius, Id, Margin, Order, Rect, RichText,
    ScrollArea, Ui, vec2,
};

use super::HelpText;
use crate::interface::InterfaceTexts;
use crate::panel_look::PanelStyle;

const WIDTH: f32 = 380.0;
const ROW_HEIGHT: f32 = 20.0;
/// How many suggestions are shown at once.
const SHOWN_ROWS: usize = 8;
/// Room the list needs under what is written, with the help of the one that is chosen.
const TALLEST: f32 = 260.0;
const MARGIN: i8 = 4;
const CORNER: u8 = 4;
const FUNCTION: Color32 = Color32::from_rgb(226, 207, 142);
const FIELD: Color32 = Color32::from_rgb(158, 193, 226);
const TEXT: Color32 = Color32::from_rgb(154, 196, 124);
const WORD: Color32 = Color32::from_rgb(164, 168, 178);

/// What can be written where the player is.
#[derive(Debug, Clone)]
pub struct CompletionList {
    spot: Spot,
    suggestions: Vec<Suggestion>,
    chosen: usize,
    /// Whether the list goes to the one that is chosen on the next picture.
    follows: bool,
}

impl CompletionList {
    /// Lists what can be written at a position, or nothing when there is nothing to tell.
    ///
    /// Everything that can be is listed when the player has asked for it.
    pub fn at(completer: &Completer, cursor: usize, is_asked: bool) -> Option<Self> {
        let spot = Spot::at(completer.script, completer.words, cursor)?;
        let written = spot.written(completer.script);
        // A word of the language is not the beginning of a name.
        let is_language = || {
            let mut words = completer.words.iter();
            words.any(|word| word.kind == WordKind::Keyword && word.range() == spot.range)
        };
        if !is_asked && spot.place == SpotPlace::Name && (written.is_empty() || is_language()) {
            return None;
        }
        let suggestions = completer.suggestions(&spot);
        let is_written = |only: &[Suggestion]| only.iter().all(|only| only.text == written);
        (!is_written(&suggestions)).then_some(Self {
            spot,
            suggestions,
            chosen: 0,
            follows: true,
        })
    }

    /// Where the player was when it was made.
    pub const fn cursor(&self) -> usize {
        self.spot.cursor
    }

    /// Where what is written begins.
    pub const fn start(&self) -> usize {
        self.spot.range.start
    }

    /// Goes to the next suggestion, or to the one before.
    pub fn step(&mut self, is_down: bool) {
        let count = self.suggestions.len();
        let step = if is_down { 1 } else { count - 1 };
        self.chosen = (self.chosen + step) % count;
        self.follows = true;
    }

    /// What writes the suggestion that is chosen, or nothing when it is already written.
    pub fn accept(&self, script: &str) -> Option<TextChange> {
        let suggestion = self.suggestions.get(self.chosen)?;
        if suggestion.text == self.spot.written(script) && self.spot.cursor == self.spot.range.end {
            return None;
        }
        let range = self.spot.range.clone();
        let is_called = matches!(&suggestion.kind, SuggestionKind::Function(functions)
            if functions.iter().any(|function| function.written == FunctionUse::Call));
        if !is_called || script[range.end..].starts_with('(') {
            return Some(TextChange::write(range, suggestion.text.clone()));
        }
        // The player goes on between the brackets when the function is given something.
        let text = format!("{}()", suggestion.text);
        let is_given = takes_values(suggestion, matches!(self.spot.place, SpotPlace::Member(_)));
        let selection = Selection::at(range.start + text.len() - usize::from(is_given));
        Some(TextChange {
            range,
            text,
            selection,
        })
    }

    /// Draws the list next to what is written, and tells whether the player has chosen a suggestion.
    pub fn show(&mut self, context: &Context, texts: &InterfaceTexts, written: Rect) -> bool {
        let is_low = written.bottom() + TALLEST > context.content_rect().bottom();
        let (pivot, place) = if is_low {
            (Align2::LEFT_BOTTOM, written.left_top())
        } else {
            (Align2::LEFT_TOP, written.left_bottom())
        };
        let frame = PanelStyle::frame()
            .inner_margin(Margin::same(MARGIN))
            .corner_radius(CornerRadius::same(CORNER));
        let area = Area::new(Id::unique("script completion"))
            .order(Order::Foreground)
            .pivot(pivot)
            .fixed_pos(place)
            .constrain(true)
            .fade_in(false);
        let shown = area.show(context, |ui| frame.show(ui, |ui| self.show_rows(ui, texts)).inner);
        shown.inner
    }

    fn show_rows(&mut self, ui: &mut Ui, texts: &InterfaceTexts) -> bool {
        ui.set_width(WIDTH);
        let spacing = ui.spacing_mut();
        spacing.item_spacing.y = 0.0;
        spacing.button_padding.y = 0.0;
        let rows = self.suggestions.len().min(SHOWN_ROWS);
        let mut is_accepted = false;
        let list = ScrollArea::vertical()
            .id_salt("suggestions")
            .max_height(rows as f32 * ROW_HEIGHT)
            .auto_shrink([false, true]);
        list.show(ui, |ui| {
            for (position, suggestion) in self.suggestions.iter().enumerate() {
                let is_chosen = position == self.chosen;
                let row = show_suggestion(ui, suggestion, is_chosen);
                if is_chosen && self.follows {
                    row.scroll_to_me(Some(Align::Center));
                }
                if row.clicked() {
                    self.chosen = position;
                    is_accepted = true;
                }
            }
        });
        self.follows = false;
        if let Some(suggestion) = self.suggestions.get(self.chosen) {
            match &suggestion.kind {
                SuggestionKind::Function(functions) => {
                    ui.separator();
                    HelpText { texts, functions }.show(ui);
                }
                SuggestionKind::Value(value) => {
                    ui.separator();
                    ui.label(RichText::new(value).monospace());
                }
                SuggestionKind::Text | SuggestionKind::Word => {}
            }
        }
        is_accepted
    }
}

/// Whether a function is given something between its brackets.
fn takes_values(suggestion: &Suggestion, is_member: bool) -> bool {
    let SuggestionKind::Function(functions) = &suggestion.kind else {
        return false;
    };
    functions.iter().any(|function| {
        let before = usize::from(is_member && function.is_of_value());
        function.parameters.len() > before
    })
}

fn show_suggestion(ui: &mut Ui, suggestion: &Suggestion, is_chosen: bool) -> egui::Response {
    let (sign, colour) = match &suggestion.kind {
        SuggestionKind::Function(functions) => {
            let is_called = functions
                .iter()
                .any(|function| function.written == FunctionUse::Call);
            if is_called {
                ("ƒ", FUNCTION)
            } else {
                ("•", FIELD)
            }
        }
        SuggestionKind::Value(_) => ("•", FIELD),
        SuggestionKind::Text => ("\"", TEXT),
        SuggestionKind::Word => ("a", WORD),
    };
    let detail = match &suggestion.kind {
        SuggestionKind::Function(functions) => functions.first().map_or("", |function| &function.gives),
        SuggestionKind::Value(value) => value,
        SuggestionKind::Text | SuggestionKind::Word => "",
    };
    let sign = RichText::new(sign).monospace().color(colour);
    let button = Button::selectable(is_chosen, (sign, RichText::new(&suggestion.text).monospace()))
        .shortcut_text(RichText::new(detail).monospace().weak())
        .truncate();
    ui.add(button.min_size(vec2(ui.available_width(), ROW_HEIGHT)))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use capsule_script::completion::Dictionary;
    use capsule_script::link::ScriptFamily;
    use capsule_script::source::{ScriptOutline, words};

    use super::*;

    /// What a script becomes when the first suggestion is accepted where `|` is.
    fn accepted(marked: &str) -> Option<String> {
        let cursor = marked.find('|').expect("a mark");
        let mut script = marked.replace('|', "");
        let words = words(&script);
        let family = ScriptFamily {
            own: Arc::new(ScriptOutline::of_words(&script, &words)),
            shared: Vec::new(),
        };
        let completer = Completer {
            script: &script,
            words: &words,
            family: &family,
            dictionary: &Dictionary::default(),
        };
        let change = CompletionList::at(&completer, cursor, false)?.accept(&script)?;
        change.apply(&mut script);
        script.insert(change.selection.cursor, '|');
        Some(script)
    }

    #[test]
    fn a_function_comes_with_its_brackets() {
        let script = "fn half(a) {}\nfn hop() {}\nfn start() { ";
        assert_eq!(
            accepted(&format!("{script}ha|")),
            Some(format!("{script}half(|)"))
        );
        assert_eq!(accepted(&format!("{script}ho|")), Some(format!("{script}hop()|")));
        assert_eq!(
            accepted(&format!("{script}ha|(3)")),
            Some(format!("{script}half|(3)"))
        );
    }

    #[test]
    fn what_is_already_written_is_not_suggested() {
        assert_eq!(accepted("fn hop() {}\nfn start() { hop|"), None);
        assert_eq!(accepted("fn start() { |"), None);
        assert_eq!(accepted("fn letter() {}\nfn start() { let|"), None);
    }
}
