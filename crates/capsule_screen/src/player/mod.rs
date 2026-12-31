//! The screen being played.

mod edited_screen;
mod edited_scripts;
mod player_error;
mod screen_clock;
mod screen_player;
mod screen_request;

pub use edited_screen::EditedScreen;
pub use edited_scripts::EditedScripts;
pub use player_error::PlayerError;
pub use screen_clock::ScreenClock;
pub use screen_player::{ScreenOpening, ScreenPlayer};
pub use screen_request::ScreenRequest;

pub use crate::script::{PrintedLine, PrintedLines};
