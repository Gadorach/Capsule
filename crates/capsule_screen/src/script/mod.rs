//! What the scripts of the screens can do.

mod actor_functions;
mod button_functions;
mod computer_functions;
mod content_functions;
mod contents_functions;
mod definition_functions;
mod easing_functions;
mod failure;
mod film_functions;
mod fitting_field;
mod handle_field;
mod layer_functions;
mod letter_functions;
mod network_functions;
mod printed_line;
mod printed_lines;
mod save_functions;
mod screen_engine;
mod screen_functions;
mod screen_state;
mod sound_functions;
mod text_functions;
mod typing_functions;

pub(crate) use fitting_field::filling_names;
pub use printed_line::PrintedLine;
pub use printed_lines::PrintedLines;
pub(crate) use screen_engine::ScreenEngine;
pub(crate) use screen_functions::SCREEN;
pub(crate) use screen_state::ScreenState;
