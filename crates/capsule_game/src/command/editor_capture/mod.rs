//! The program without any window, whose picture is saved once something is done in it.

mod captured_program;
mod definition_argument;
#[expect(clippy::module_inception, reason = "the type the module is about")]
mod editor_capture;

pub use captured_program::CapturedProgram;
use definition_argument::DefinitionArgument;
pub use editor_capture::EditorCapture;
