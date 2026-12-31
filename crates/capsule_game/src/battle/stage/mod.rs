//! The stage of a battle as the cameras see it, with what stands on it.

mod obstacle_view;
mod solid_piece;
mod stage_view;
mod veil;
mod veiled_piece;

pub use obstacle_view::ObstacleView;
pub use solid_piece::SolidPiece;
pub use stage_view::StageView;
pub use veil::{Veil, VeilRequest};
pub use veiled_piece::VeiledPiece;
