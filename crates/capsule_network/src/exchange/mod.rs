//! What each computer plays, tick after tick, as it goes from one to another.

mod input_book;
mod input_frame;
mod input_run;

pub use input_book::{InputBook, InputBookError, RunRequest};
pub use input_frame::{InputFrame, InputFrameError};
pub use input_run::{InputRun, InputRunError};
