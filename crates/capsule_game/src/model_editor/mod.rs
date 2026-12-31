//! The editor of the models, which opens any model of the game.

mod catalogue;
mod files;
mod held_keys;
#[expect(clippy::module_inception, reason = "the type the module is about")]
mod model_editor;
mod model_editor_view;
mod model_place;
mod model_request;
mod opened;
mod panels;
mod playing_time;
mod saving;
#[cfg(test)]
mod tests;
mod viewport;
mod work;

pub use files::{ModelQuestion, OpenedQuestion};
pub use held_keys::HeldKeys;
pub use model_editor::ModelEditor;
pub use model_editor_view::ModelEditorView;
pub use model_place::ModelPlace;
pub use model_request::ModelRequest;
