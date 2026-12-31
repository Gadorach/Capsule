//! The editor of what the game knows: its borgs, its missions, its commanders and the rest.

mod choices;
#[expect(clippy::module_inception, reason = "the type the module is about")]
mod content_editor;
mod content_editor_view;
mod content_question;
mod content_request;
mod fields;
mod neighbours;
mod opened;
mod panels;
mod preview;
#[cfg(test)]
mod tests;

pub use content_editor::ContentEditor;
pub use content_editor_view::ContentEditorView;
pub use content_question::ContentQuestion;
pub use content_request::ContentRequest;
