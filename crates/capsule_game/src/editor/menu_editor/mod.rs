//! What puts the panels of the editor together, and what it does with them.

mod adding;
mod contents_section;
mod going;
#[expect(clippy::module_inception, reason = "the type the module is about")]
mod menu_editor;
mod panel;
mod picture_touch;
mod player_files;
mod removing;
mod saving;
mod space_panels;

pub use menu_editor::MenuEditor;
