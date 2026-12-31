//! The editor of the scripts of the screens, which tries them in the game.

mod catalogue;
mod code;
mod document;
mod editor_action;
mod knowledge;
mod open_dialog;
mod panels;
#[expect(clippy::module_inception, reason = "the type the module is about")]
mod script_editor;
mod script_editor_view;
mod trial;

use editor_action::EditorAction;
use open_dialog::OpenDialog;
pub use script_editor::ScriptEditor;
pub use script_editor_view::ScriptEditorView;
