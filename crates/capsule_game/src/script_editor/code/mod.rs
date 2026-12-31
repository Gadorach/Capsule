//! The text of a script: what is written, and what is told about it.

mod code_answers;
mod code_area;
mod code_colours;
mod code_keys;
mod code_marks;
mod code_outcome;
mod code_text;
mod code_view;
mod completion_list;
mod difference_view;
mod find_bar;
mod found_places;
mod help_text;

pub use code_area::CodeArea;
pub use code_colours::CodeColours;
use code_keys::CodeKeys;
use code_marks::CodeMarks;
pub use code_outcome::CodeOutcome;
use code_text::CodeText;
pub use code_view::CodeView;
pub use completion_list::CompletionList;
pub use difference_view::DifferenceView;
use find_bar::{FindBar, FindOutcome, next_place};
pub use help_text::HelpText;
