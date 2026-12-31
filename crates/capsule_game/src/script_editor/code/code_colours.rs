use capsule_script::source::{Word, WordKind};
use egui::Color32;

use super::super::document::LineChange;

/// The colours of the text of a script.
#[derive(Debug, Clone, Copy)]
pub struct CodeColours;

impl CodeColours {
    /// What is behind the text.
    pub const BACKGROUND: Color32 = Color32::from_rgb(26, 27, 30);
    /// What is behind the numbers of the lines.
    pub const GUTTER: Color32 = Color32::from_rgb(32, 33, 37);
    /// What is behind the line that is written.
    pub const CURRENT_LINE: Color32 = Color32::from_rgb(35, 37, 42);
    /// The numbers of the lines.
    pub const NUMBER: Color32 = Color32::from_rgb(104, 108, 118);
    /// The number of the line that is written.
    pub const CURRENT_NUMBER: Color32 = Color32::from_rgb(205, 208, 216);
    /// What is wrong.
    pub const FAULT: Color32 = Color32::from_rgb(236, 92, 84);
    /// What is behind a pair of brackets.
    pub const PAIR: Color32 = Color32::from_rgb(78, 84, 98);
    /// What is behind what is looked for.
    pub const FOUND: Color32 = Color32::from_rgb(92, 78, 30);
    /// What is behind what is selected.
    pub const SELECTED: Color32 = Color32::from_rgb(140, 82, 28);
    /// What is behind the names that are the one that is written.
    pub const SAME_NAME: Color32 = Color32::from_rgb(48, 53, 64);
    /// A line that is missing.
    pub const REMOVED: Color32 = Color32::from_rgb(196, 84, 78);
    /// A line that is new.
    pub const ADDED: Color32 = Color32::from_rgb(96, 164, 92);
    const CHANGED: Color32 = Color32::from_rgb(86, 142, 196);
    const PLAIN: Color32 = Color32::from_rgb(214, 217, 224);
    const COMMENT: Color32 = Color32::from_rgb(118, 136, 112);
    const KEYWORD: Color32 = Color32::from_rgb(222, 146, 92);
    const FUNCTION: Color32 = Color32::from_rgb(226, 207, 142);
    const FIELD: Color32 = Color32::from_rgb(158, 193, 226);
    const FIGURE: Color32 = Color32::from_rgb(186, 170, 226);
    const TEXT: Color32 = Color32::from_rgb(154, 196, 124);
    const SYMBOL: Color32 = Color32::from_rgb(164, 168, 178);

    /// The colour of a word, those around it telling what a name is.
    pub fn word(script: &str, words: &[Word], index: usize) -> Color32 {
        let word = words[index];
        let is_symbol = |index: usize, symbol| {
            let word = words.get(index);
            word.is_some_and(|word| word.is_symbol(script, symbol))
        };
        match word.kind {
            WordKind::Comment => Self::COMMENT,
            WordKind::Keyword => Self::KEYWORD,
            WordKind::Number => Self::FIGURE,
            WordKind::Text => Self::TEXT,
            WordKind::Symbol => Self::SYMBOL,
            WordKind::Name if is_symbol(index + 1, '(') => Self::FUNCTION,
            WordKind::Name if index > 0 && is_symbol(index - 1, '.') => Self::FIELD,
            WordKind::Name => Self::PLAIN,
        }
    }

    /// The colour of a word, or of a text without any.
    pub fn word_or_plain(script: &str, words: &[Word], index: usize) -> Color32 {
        let is_there = index < words.len();
        if is_there {
            Self::word(script, words, index)
        } else {
            Self::PLAIN
        }
    }

    /// The colour of the mark of a line that is not the original one.
    pub const fn change(change: LineChange) -> Color32 {
        match change {
            LineChange::Added => Self::ADDED,
            LineChange::Changed => Self::CHANGED,
            LineChange::AfterRemoved => Self::REMOVED,
        }
    }
}
