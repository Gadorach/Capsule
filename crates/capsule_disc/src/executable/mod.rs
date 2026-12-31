//! The game's executable, read as data only: its tables describe the borgs, never its code.

mod address;
mod dol_executable;
mod dol_executable_error;

pub use address::Address;
pub use dol_executable::DolExecutable;
pub use dol_executable_error::DolExecutableError;
