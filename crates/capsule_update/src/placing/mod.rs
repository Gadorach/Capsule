//! How a release takes the place of the former one in the folder of the game, all of it or nothing.

mod game_folder;
mod placing_error;
mod update_lock;
mod update_placing;
mod update_plan;

pub use game_folder::GameFolder;
pub use placing_error::PlacingError;
pub use update_lock::UpdateLock;
pub use update_plan::UpdatePlan;
