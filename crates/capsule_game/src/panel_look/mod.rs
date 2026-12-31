//! How the panels of the editors look, and what they ask the same way.

mod colour_levels;
mod icon;
mod panel_style;
mod question_dialog;
mod save_notice;
mod searched_choice;
mod unsaved_answer;
mod unsaved_dialog;
mod writing_menu;

pub use colour_levels::{colour_of, levels_of, shown_colour};
pub use icon::{BUTTON_WIDTH, Icon};
pub use panel_style::{ICON_SIZE, PanelStyle};
pub use question_dialog::QuestionDialog;
pub use save_notice::SaveNotice;
pub use searched_choice::SearchedChoice;
pub use unsaved_answer::UnsavedAnswer;
pub use unsaved_dialog::UnsavedDialog;
pub use writing_menu::writing_menu;
