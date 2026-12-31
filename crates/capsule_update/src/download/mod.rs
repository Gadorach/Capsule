//! How a copy of the game gets the files of a release from the server.

mod needed_file;
mod update_call;
mod update_fault;
mod update_source;

pub use needed_file::NeededFile;
pub use update_call::UpdateCall;
pub use update_fault::UpdateFault;
pub use update_source::UpdateSource;
