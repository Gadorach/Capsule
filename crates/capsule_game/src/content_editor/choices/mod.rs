//! What the fields can have, with the names the player reads.

mod choice;
mod choice_shelf;
mod localised_value;
mod numbered_names;
mod one_line;
mod seen_colours;
mod value_names;

pub use choice::Choice;
pub use choice_shelf::ChoiceShelf;
pub use localised_value::{is_localised, is_text_of};
pub use numbered_names::{free_name, in_order, split_number};
pub use one_line::on_one_line;
pub use seen_colours::SeenColours;
pub use value_names::ValueNames;
