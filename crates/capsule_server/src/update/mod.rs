//! How the server gives the releases of the game, to copies that it does not know.

mod file_pieces;
mod update_desk;
mod update_error;

pub use update_desk::UpdateDesk;
pub use update_error::UpdateError;
