//! Joins a script with the ones it uses.

mod link_error;
mod linker;
mod script_family;

pub use link_error::LinkError;
pub use linker::Linker;
pub use script_family::ScriptFamily;
