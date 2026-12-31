//! What the owner of the server writes to it while it runs.

mod console_order;
mod keyboard;

pub use console_order::{ConsoleOrder, ConsoleOrderError};
pub use keyboard::listen;
