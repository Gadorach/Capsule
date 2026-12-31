//! What tells the player and the log that something went wrong.

mod causes;
mod failure_report;
mod log_output;

pub use causes::causes;
pub use failure_report::{report_failure, report_panics, report_usage, run_guarded};
pub use log_output::start_log;
