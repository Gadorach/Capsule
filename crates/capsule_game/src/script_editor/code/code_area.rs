use std::sync::Arc;

use capsule_script::completion::CallHelp;
use capsule_script::editing::Selection;
use egui::style::ScrollAnimation;
use egui::text_selection::text_cursor_state::byte_index_from_char_index;
use egui::{
    Align, EventFilter, FontId, Frame, Galley, Key, Margin, Modifiers, PointerButton, Pos2, Rect, Response,
    ScrollArea, Shape, TextBuffer, TextEdit, Ui, UiBuilder, vec2,
};

use super::code_answers::CodeAnswers;
use super::found_places::FoundPlaces;
use super::{
    CodeColours, CodeKeys, CodeMarks, CodeOutcome, CodeText, CodeView, CompletionList, FindBar, FindOutcome,
    HelpText, next_place,
};
use crate::script_editor::document::{Caret, ScriptDocument};

const USUAL_SIZE: f32 = 13.0;
const SIZES: [f32; 2] = [8.0, 28.0];
/// Size of what is written about the text, against the one of the text.
const NOTE_SHARE: f32 = 0.9;
/// Room for the numbers of the lines, besides their figures.
const GUTTER_MARGIN: f32 = 22.0;
/// Fewest figures there is room for.
const LEAST_FIGURES: usize = 3;
/// Room after the longest line.
const AFTER_LINE: f32 = 40.0;
/// Room that stays around the cursor, in lines.
const AROUND_CURSOR: f32 = 2.0;
const GAP: f32 = 4.0;
const HELP_WIDTH: f32 = 420.0;

/// Shows the text of a script and lets the player write it.
#[derive(Debug, Clone)]
pub struct CodeArea {
    /// Size of the letters.
    size: f32,
    text: CodeText,
    keys: CodeKeys,
    completion: Option<CompletionList>,
    find: Option<FindBar>,
    found: FoundPlaces,
    answers: CodeAnswers,
    /// How many lines were seen on the last picture.
    page: usize,
}

/// Where the text is on the screen.
#[derive(Debug, Clone)]
struct ShownText {
    response: Response,
    galley: Arc<Galley>,
    origin: Pos2,
    seen: Rect,
}

impl Default for CodeArea {
    fn default() -> Self {
        Self {
            size: USUAL_SIZE,
            text: CodeText::default(),
            keys: CodeKeys::default(),
            completion: None,
            find: None,
            found: FoundPlaces::default(),
            answers: CodeAnswers::default(),
            page: 1,
        }
    }
}

impl CodeArea {
    /// Size of the letters.
    pub const fn size(&self) -> f32 {
        self.size
    }

    /// Leaves what is over the text, and tells whether there was something.
    pub fn leave(&mut self) -> bool {
        self.completion.take().is_some() || self.find.take().is_some()
    }

    /// The function that is being given something where the player writes.
    pub fn call(&mut self, document: &ScriptDocument, view: CodeView) -> Option<&CallHelp> {
        self.answers.call(document, &view.completer(document))
    }

    /// Draws the text, and follows what the player does with it.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        document: &mut ScriptDocument,
        view: CodeView,
    ) -> Option<CodeOutcome> {
        let has_keys = ui.memory(|memory| memory.has_focus(document.id));
        let mut outcome = self.take_keys(ui, document, view, has_keys);
        self.show_find(ui, document, view);
        let before = document.revision;
        let mut followed = super::code_keys::FollowedKeys::default();
        if has_keys {
            let page = self.page;
            followed = self.keys.follow(ui, document, &mut self.completion, page);
        } else {
            self.completion = None;
        }
        if followed.leaves && self.find.take().is_none() {
            ui.memory_mut(|memory| memory.surrender_focus(document.id));
        }
        let area = ui.available_rect_before_wrap();
        self.follow_zoom(ui, area);
        let font = FontId::monospace(self.size.round());
        let figures = document.reading.lines.count().ilog10() as usize + 1;
        let figure = ui.fonts_mut(|fonts| fonts.glyph_width(&font, '0'));
        let width = GUTTER_MARGIN + figure * figures.max(LEAST_FIGURES) as f32;
        let (gutter, code) = area.split_left_right_at_x(area.left() + width);
        ui.painter().rect_filled(code, 0.0, CodeColours::BACKGROUND);
        let mut inside = ui.new_child(UiBuilder::new().max_rect(code));
        let shown = self.show_text(&mut inside, document, &font);
        ui.advance_cursor_after_rect(area);
        let marks = CodeMarks {
            document,
            galley: Arc::clone(&shown.galley),
            origin: shown.origin,
            seen: shown.seen,
        };
        self.page = marks.seen_lines().len().saturating_sub(1).max(1);
        let painter = ui.painter().with_clip_rect(gutter);
        marks.write_numbers(&painter, gutter, &font);
        let is_changed = document.revision != before;
        let is_followed = followed.has_typed || (is_changed && self.completion.is_some());
        if is_followed || followed.asks_suggestions {
            let completer = view.completer(document);
            let cursor = document.selection.cursor;
            self.completion = CompletionList::at(&completer, cursor, followed.asks_suggestions);
        }
        self.show_completion(ui, document, view, &shown);
        self.show_word(ui, document, view, &shown);
        if shown.response.clicked() && ui.input(|input| input.modifiers.command) {
            outcome = definition(ui, document, view).or(outcome);
        }
        outcome
    }

    /// Follows the keys that go somewhere.
    fn take_keys(
        &mut self,
        ui: &Ui,
        document: &mut ScriptDocument,
        view: CodeView,
        has_keys: bool,
    ) -> Option<CodeOutcome> {
        let pressed = |modifiers, key| ui.input_mut(|input| input.consume_key(modifiers, key));
        let selected = document.text[document.selection.range()].to_owned();
        for (key, replaces) in [(Key::F, false), (Key::H, true)] {
            if pressed(Modifiers::COMMAND, key) {
                self.completion = None;
                self.find.get_or_insert_default().look_for(&selected, replaces);
            }
        }
        for (modifiers, is_back) in [(Modifiers::SHIFT, true), (Modifiers::NONE, false)] {
            if pressed(modifiers, Key::F3)
                && let Some(find) = &self.find
            {
                self.found.follow(document, &find.search);
                let selection = document.selection.range();
                let place = if is_back {
                    let before = self
                        .found
                        .places
                        .partition_point(|place| place.start < selection.start);
                    let before = before
                        .checked_sub(1)
                        .and_then(|before| self.found.places.get(before));
                    before.or(self.found.places.last())
                } else {
                    next_place(&self.found.places, selection.end.max(selection.start + 1))
                };
                if let Some(place) = place.cloned() {
                    document.select(Selection::of(place), ui.ctx());
                }
            }
        }
        if pressed(Modifiers::COMMAND, Key::G) {
            return Some(CodeOutcome::AskLine);
        }
        if has_keys && pressed(Modifiers::NONE, Key::F12) {
            return definition(ui, document, view);
        }
        None
    }

    /// Draws what is looked for, and goes there.
    fn show_find(&mut self, ui: &mut Ui, document: &mut ScriptDocument, view: CodeView) {
        let Some(find) = &mut self.find else {
            return;
        };
        let start = document.selection.range().start;
        if self.found.follow(document, &find.search)
            && let Some(place) = next_place(&self.found.places, start)
        {
            document.select(Selection::of(place.clone()), ui.ctx());
        }
        match find.show(
            ui,
            view.texts,
            &document.text,
            document.selection,
            &self.found.places,
        ) {
            Some(FindOutcome::Go(place)) => document.select(Selection::of(place), ui.ctx()),
            Some(FindOutcome::Replace(change)) => {
                document.change(&change, ui.ctx());
                self.found.follow(document, &find.search);
                let place = next_place(&self.found.places, document.selection.cursor);
                if let Some(place) = place.cloned() {
                    document.select(Selection::of(place), ui.ctx());
                }
            }
            Some(FindOutcome::Leave) => {
                self.find = None;
                document.select(document.selection, ui.ctx());
            }
            None => {}
        }
    }

    /// Changes the size of the letters with the wheel.
    fn follow_zoom(&mut self, ui: &Ui, area: Rect) {
        if ui.rect_contains_pointer(area) {
            let [smallest, largest] = SIZES;
            let zoom = ui.input(|input| input.zoom_delta());
            self.size = (self.size * zoom).clamp(smallest, largest);
        }
    }

    /// Draws the text itself, which receives the keys that are left.
    fn show_text(&mut self, ui: &mut Ui, document: &mut ScriptDocument, font: &FontId) -> ShownText {
        let Self {
            text, find, found, ..
        } = self;
        let finds = find.as_ref().is_some_and(|find| find.has_keys);
        let room = ui.available_size();
        let area = ScrollArea::both().id_salt(document.id).auto_shrink(false);
        let shown = area.show(ui, |ui| {
            let behind = ui.painter().add(Shape::Noop);
            let width = text.galley(ui, &document.text, font).size().x + AFTER_LINE;
            let mut layouter = |ui: &Ui, written: &dyn TextBuffer, _| text.galley(ui, written.as_str(), font);
            let output = TextEdit::multiline(&mut document.text)
                .id(document.id)
                .font(font.clone())
                .frame(Frame::NONE)
                .margin(Margin::ZERO)
                .event_filter(EventFilter {
                    tab: true,
                    horizontal_arrows: true,
                    vertical_arrows: true,
                    escape: true,
                })
                .desired_width(width)
                .min_size(vec2(width.max(room.x), room.y))
                .layouter(&mut layouter)
                .show(ui);
            let response = output.response.response;
            if let Some(range) = output.cursor_range {
                document.selection = Caret::read(&document.text, range);
            }
            if response.changed() {
                document.follow(ui.input(|input| input.time));
            }
            let jump = document.jump.take();
            let marks = CodeMarks {
                document,
                galley: Arc::clone(&output.galley),
                origin: output.galley_pos,
                seen: ui.clip_rect(),
            };
            let mut shapes = vec![marks.shapes(if find.is_some() { &found.places } else { &[] })];
            if !response.has_focus() {
                shapes.extend(marks.selection());
            }
            ui.painter().set(behind, shapes);
            marks.write_fault(ui.painter(), font.size * NOTE_SHARE);
            if let Some(selection) = jump {
                if !finds {
                    response.request_focus();
                }
                if let Some(place) = marks.place(selection.cursor) {
                    let around = place.expand2(vec2(AFTER_LINE, place.height() * AROUND_CURSOR));
                    let is_far = !marks.seen.intersects(around);
                    let align = is_far.then_some(Align::Center);
                    ui.scroll_to_rect_animation(around, align, ScrollAnimation::none());
                }
            }
            (response, output.galley, output.galley_pos)
        });
        let (response, galley, origin) = shown.inner;
        ShownText {
            response,
            galley,
            origin,
            seen: shown.inner_rect,
        }
    }

    /// Draws what can be written, and writes what the player chooses.
    fn show_completion(&mut self, ui: &Ui, document: &mut ScriptDocument, view: CodeView, shown: &ShownText) {
        let is_followed = |list: &mut CompletionList| list.cursor() == document.selection.cursor;
        self.completion.take_if(|list| !is_followed(list));
        let Some(list) = &mut self.completion else {
            return;
        };
        let marks = CodeMarks {
            document,
            galley: Arc::clone(&shown.galley),
            origin: shown.origin,
            seen: shown.seen,
        };
        let place = marks.place(list.start()).unwrap_or(shown.seen);
        if list.show(ui.ctx(), view.texts, place) {
            let change = list.accept(&document.text);
            self.completion = None;
            if let Some(change) = change {
                document.change(&change, ui.ctx());
            }
        }
    }

    /// Tells what is known about the word under the pointer.
    fn show_word(&mut self, ui: &Ui, document: &ScriptDocument, view: CodeView, shown: &ShownText) {
        let is_down = ui.input(|input| input.pointer.button_down(PointerButton::Primary));
        let pointer = shown
            .response
            .hover_pos()
            .filter(|_| !is_down && self.completion.is_none());
        let Some(pointer) = pointer.filter(|pointer| shown.seen.contains(*pointer)) else {
            return;
        };
        let marks = CodeMarks {
            document,
            galley: Arc::clone(&shown.galley),
            origin: shown.origin,
            seen: shown.seen,
        };
        let letter = shown.galley.cursor_from_pos(pointer - shown.origin);
        let position = byte_index_from_char_index(&document.text, letter.index).0;
        let Some(index) = document.reading.word_at(position) else {
            return;
        };
        let word = document.reading.words[index];
        let is_over = marks
            .place(word.start)
            .zip(marks.place(word.end))
            .is_some_and(|(start, end)| {
                let rect = start.with_max_x(end.right());
                rect.contains(pointer)
            });
        let fault = document.fault.as_ref().filter(|fault| {
            let place = fault
                .place()
                .map(|step| document.reading.position(&document.text, step.line, step.column));
            place.is_some_and(|place| word.range().contains(&place))
        });
        let help = self.answers.word(document, &view.completer(document), index);
        if !is_over || (help.is_none() && fault.is_none()) {
            return;
        }
        shown.response.clone().on_hover_ui_at_pointer(|ui| {
            ui.set_max_width(HELP_WIDTH);
            if let Some(fault) = fault {
                ui.colored_label(CodeColours::FAULT, &fault.message);
            }
            let Some(help) = help else {
                return;
            };
            if let Some(value) = &help.value {
                ui.monospace(value);
            }
            let functions = &help.functions;
            HelpText {
                texts: view.texts,
                functions,
            }
            .show(ui);
            ui.add_space(GAP);
        });
    }
}

/// Goes to the function whose name is where the player is, or gives the shared script it is in.
fn definition(ui: &Ui, document: &mut ScriptDocument, view: CodeView) -> Option<CodeOutcome> {
    let index = document.reading.word_at(document.selection.cursor)?;
    let name = document.reading.words[index].text(&document.text).to_owned();
    let (script, line) = {
        let (script, function) = view.family.named(&name).next()?;
        (script.cloned(), function.lines.start)
    };
    match script {
        Some(script) => Some(CodeOutcome::Definition { script, line }),
        None => {
            document.go_to(line, 0, ui.ctx());
            None
        }
    }
}
