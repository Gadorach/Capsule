//! What the text of a script is made of, even while it is being written and cannot be compiled.

mod nesting;
mod outline;
mod outlined_function;
mod text_lines;
mod word;
mod word_kind;
mod word_reader;

pub use nesting::{enclosing_pair, matching_pair};
pub use outline::{ScriptOutline, THIS};
pub use outlined_function::OutlinedFunction;
pub use text_lines::TextLines;
pub use word::Word;
pub use word_kind::WordKind;
pub use word_reader::words;
