//! The fields of a definition, each one with what changes it.

mod choice_picker;
mod field_card;
mod field_spot;
mod field_tools;
mod file_view;
mod form_answer;
mod form_view;
mod held_view;
mod keyed_view;
mod language_rows;
mod letter_colours;
mod list_view;
mod marked_field;
mod new_value;
mod value_view;

pub use choice_picker::ChoicePicker;
pub use form_answer::FormAnswer;
pub use form_view::FormView;

use field_card::FieldCard;
use field_spot::FieldSpot;
use field_tools::{COPY, LABEL_WIDTH, REMOVE, show_colour, small_button, small_icon};
use file_view::FileView;
use held_view::HeldView;
use keyed_view::KeyedView;
use language_rows::LanguageRows;
use letter_colours::LetterColours;
use list_view::ListView;
use marked_field::MarkedField;
use new_value::NewValue;
use value_view::ValueView;
