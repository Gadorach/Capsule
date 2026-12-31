//! What the player adds to a screen.

mod free_name;
mod new_choice;
mod new_layer;
mod new_piece;
mod piece_arrival;
mod renaming;

pub use free_name::free_name;
pub use new_choice::{forget_choices, new_choice};
pub use new_layer::{LayerKind, add_layer, free_camera};
pub use new_piece::NewPiece;
pub use piece_arrival::arrival;
pub use renaming::{rename_layer, rename_piece};
