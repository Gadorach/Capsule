use std::ops::Range;

use capsule_script::editing::{Search, Selection, TextChange};
use egui::{Button, Frame, Key, Margin, TextEdit, Ui};

use crate::interface::InterfaceTexts;

const FIELD_WIDTH: f32 = 170.0;
const MARGIN: Margin = Margin::symmetric(8, 3);
/// Largest share of the width that each field has.
const LARGEST_FIELD: f32 = 0.3;
const PREVIOUS: &str = "\u{2191}";
const NEXT: &str = "\u{2193}";
const CLOSE: &str = "\u{d7}";

/// What the player looks for in a script, and what is written instead.
#[derive(Debug, Clone, Default)]
pub struct FindBar {
    /// What is looked for.
    pub search: Search,
    written: String,
    /// Whether something else can be written instead.
    pub replaces: bool,
    /// Whether the first field takes the keys on the next picture.
    takes_keys: bool,
    /// Whether one of the fields has the keys.
    pub has_keys: bool,
}

/// What the player does there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FindOutcome {
    /// Goes to a place.
    Go(Range<usize>),
    /// Writes something else.
    Replace(TextChange),
    /// Goes back to the script.
    Leave,
}

/// The first place from a position, or the first one of the text when there is none after.
pub fn next_place(found: &[Range<usize>], position: usize) -> Option<&Range<usize>> {
    let after = found.partition_point(|place| place.start < position);
    found.get(after).or(found.first())
}

impl FindBar {
    /// Looks for something, the last search staying when there is nothing new to look for.
    pub fn look_for(&mut self, wanted: &str, replaces: bool) {
        if !wanted.is_empty() && !wanted.contains('\n') {
            wanted.clone_into(&mut self.search.wanted);
        }
        self.replaces = replaces;
        self.takes_keys = true;
    }

    /// Draws the bar, `found` being where what is looked for is.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        texts: &InterfaceTexts,
        script: &str,
        selection: Selection,
        found: &[Range<usize>],
    ) -> Option<FindOutcome> {
        let width = FIELD_WIDTH.min(ui.available_width() * LARGEST_FIELD);
        let current = selection.range();
        let next = next_place(found, current.end.max(current.start + 1));
        let before = found.partition_point(|place| place.start < current.start);
        let previous = before
            .checked_sub(1)
            .map_or(found.last(), |before| found.get(before));
        let mut outcome = None;
        let frame = Frame::new().inner_margin(MARGIN);
        frame.show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                let field =
                    TextEdit::singleline(&mut self.search.wanted).hint_text(texts.interface("search"));
                let field = ui.add(field.desired_width(width));
                if std::mem::take(&mut self.takes_keys) {
                    field.request_focus();
                }
                let (enters, is_back) =
                    ui.input(|input| (input.key_pressed(Key::Enter), input.modifiers.shift));
                let is_entered = field.lost_focus() && enters;
                if is_entered {
                    field.request_focus();
                }
                self.has_keys = field.has_focus();
                let is_left = field.lost_focus() && ui.input(|input| input.key_pressed(Key::Escape));
                let case = ui.selectable_label(self.search.follows_case, "Aa");
                self.search.follows_case ^= case.on_hover_text(texts.interface("match_case")).clicked();
                let whole = ui.selectable_label(self.search.is_whole, "ab|");
                self.search.is_whole ^= whole.on_hover_text(texts.interface("whole_word")).clicked();
                let position = found.iter().position(|place| *place == current);
                let position = position.map_or_else(String::new, |position| format!("{}/", position + 1));
                ui.weak(format!("{position}{}", found.len()));
                let is_there = !found.is_empty();
                let goes_back = ui.add_enabled(is_there, Button::new(PREVIOUS)).clicked();
                let goes_on = ui.add_enabled(is_there, Button::new(NEXT)).clicked();
                if goes_back || (is_entered && is_back) {
                    outcome = previous.cloned().map(FindOutcome::Go);
                } else if goes_on || is_entered {
                    outcome = next.cloned().map(FindOutcome::Go);
                }
                if self.replaces {
                    let field =
                        TextEdit::singleline(&mut self.written).hint_text(texts.interface("replace_with"));
                    self.has_keys |= ui.add(field.desired_width(width)).has_focus();
                    if ui
                        .add_enabled(is_there, Button::new(texts.interface("replace")))
                        .clicked()
                    {
                        outcome = Some(match found.contains(&current) {
                            true => FindOutcome::Replace(TextChange::write(current, self.written.clone())),
                            false => FindOutcome::Go(next.cloned().unwrap_or(current)),
                        });
                    }
                    if ui
                        .add_enabled(is_there, Button::new(texts.interface("replace_all")))
                        .clicked()
                    {
                        let change = self.search.replace_all(script, &self.written);
                        outcome = change.map(FindOutcome::Replace);
                    }
                }
                if ui.button(CLOSE).clicked() || is_left {
                    outcome = Some(FindOutcome::Leave);
                }
            })
        });
        outcome
    }
}
