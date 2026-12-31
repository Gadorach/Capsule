//! The files the player gives the editor, and those it writes for them.

mod file_answers;
mod model_question;
mod opened_question;

pub use file_answers::follow_file;
pub use model_question::ModelQuestion;
pub use opened_question::OpenedQuestion;
