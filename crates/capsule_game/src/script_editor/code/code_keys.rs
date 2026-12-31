use std::collections::VecDeque;

use capsule_script::editing::{
    Selection, TextChange, erased, indent, new_line, outdent, toggle_comment, typed,
};
use egui::{Event, Key, Modifiers, Ui};

use super::CompletionList;
use crate::script_editor::document::ScriptDocument;

/// The keys that go elsewhere in a text, or that erase it.
const MOVING: [Key; 8] = [
    Key::ArrowDown,
    Key::ArrowLeft,
    Key::ArrowRight,
    Key::ArrowUp,
    Key::Backspace,
    Key::Delete,
    Key::End,
    Key::Home,
];

/// What became of the keys that write a script.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct FollowedKeys {
    /// Whether a letter has been written, after which suggestions can be told.
    pub(super) has_typed: bool,
    /// Whether the player has asked what can be written.
    pub(super) asks_suggestions: bool,
    /// Whether the player leaves the text.
    pub(super) leaves: bool,
}

/// The keys that write a script otherwise than any other text.
#[derive(Debug, Clone, Default)]
pub(super) struct CodeKeys {
    /// What came after a key that changes the text by itself, for the next picture.
    held: Vec<Event>,
}

impl CodeKeys {
    /// Follows the keys before the text does, which receives the others.
    ///
    /// `page` is the number of lines that are shown.
    pub(super) fn follow(
        &mut self,
        ui: &Ui,
        document: &mut ScriptDocument,
        completion: &mut Option<CompletionList>,
        page: usize,
    ) -> FollowedKeys {
        let events = ui.input_mut(|input| std::mem::take(&mut input.events));
        let mut waiting: VecDeque<_> = self.held.drain(..).chain(events).collect();
        let mut passed = Vec::new();
        let mut followed = FollowedKeys::default();
        while let Some(event) = waiting.pop_front() {
            let Some(action) = KeyAction::of(&event, document, completion.as_ref()) else {
                followed.has_typed |= matches!(event, Event::Text(_));
                passed.push(event);
                continue;
            };
            if passed.iter().any(writes) {
                // The text first follows what was pressed before.
                self.held.push(event);
                self.held.extend(waiting);
                break;
            }
            match action {
                KeyAction::Change(change) => {
                    followed.has_typed |= matches!(event, Event::Text(_));
                    *completion = None;
                    document.change(&change, ui.ctx());
                }
                KeyAction::Go(step) => {
                    *completion = None;
                    document.select(step.in_text(document, page), ui.ctx());
                }
                KeyAction::Step { is_down } => {
                    if let Some(completion) = completion {
                        completion.step(is_down);
                    }
                }
                KeyAction::Leave => followed.leaves = completion.take().is_none(),
                KeyAction::Suggest => followed.asks_suggestions = true,
            }
        }
        ui.input_mut(|input| input.events = passed);
        followed
    }
}

/// How far the cursor goes at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PageStep {
    is_down: bool,
    /// Whether what is passed is selected.
    selects: bool,
}

impl PageStep {
    fn in_text(self, document: &ScriptDocument, page: usize) -> Selection {
        let (line, column) = document.reading.place(&document.text, document.selection.cursor);
        let line = if self.is_down {
            line + page
        } else {
            line.saturating_sub(page)
        };
        let cursor = document.reading.position(&document.text, line, column);
        let anchor = if self.selects {
            document.selection.anchor
        } else {
            cursor
        };
        Selection { anchor, cursor }
    }
}

/// What a key does by itself.
#[derive(Debug, Clone, PartialEq, Eq)]
enum KeyAction {
    /// It changes the text.
    Change(TextChange),
    /// It goes one page further.
    Go(PageStep),
    /// It goes to another suggestion.
    Step { is_down: bool },
    /// It closes the suggestions, or leaves the text when there are none.
    Leave,
    /// It asks for suggestions.
    Suggest,
}

impl KeyAction {
    fn of(event: &Event, document: &ScriptDocument, completion: Option<&CompletionList>) -> Option<Self> {
        let (script, selection) = (document.text.as_str(), document.selection);
        let (key, modifiers) = match event {
            Event::Text(text) => {
                let mut letters = text.chars();
                let letter = letters.next().filter(|_| letters.next().is_none())?;
                return typed(script, &document.reading.words, selection, letter).map(Self::Change);
            }
            Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } => (*key, *modifiers),
            _ => return None,
        };
        let is_plain = !modifiers.command && !modifiers.alt;
        if let Some(completion) = completion.filter(|_| is_plain && !modifiers.shift) {
            let accepted = || completion.accept(script).map(Self::Change);
            let action = match key {
                Key::ArrowDown => Some(Self::Step { is_down: true }),
                Key::ArrowUp => Some(Self::Step { is_down: false }),
                Key::Enter | Key::Tab => accepted(),
                _ => None,
            };
            if action.is_some() {
                return action;
            }
        }
        let change = match key {
            Key::Enter if is_plain => new_line(script, selection),
            Key::Tab if is_plain && modifiers.shift => outdent(script, selection),
            Key::Tab if is_plain => indent(script, selection),
            Key::Backspace if modifiers.is_none() => erased(script, selection)?,
            Key::Slash | Key::Colon if modifiers.command => toggle_comment(script, selection),
            Key::Escape => return Some(Self::Leave),
            Key::Space if modifiers.matches_logically(Modifiers::COMMAND) => return Some(Self::Suggest),
            Key::PageUp | Key::PageDown if is_plain => {
                return Some(Self::Go(PageStep {
                    is_down: key == Key::PageDown,
                    selects: modifiers.shift,
                }));
            }
            _ => return None,
        };
        Some(Self::Change(change))
    }
}

/// Whether the text follows an event by changing or by going elsewhere.
fn writes(event: &Event) -> bool {
    match event {
        Event::Text(_) | Event::Paste(_) | Event::Cut | Event::Ime(_) => true,
        Event::Key {
            key,
            pressed: true,
            modifiers,
            ..
        } => modifiers.command || MOVING.contains(key),
        _ => false,
    }
}
