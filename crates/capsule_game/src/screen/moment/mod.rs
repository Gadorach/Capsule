//! What a screen shows after a tick, and what is between two of these moments.

mod actor_reader;
mod borg_reader;
mod layer_moment;
mod layer_view;
mod piece_grip;
mod piece_moment;
mod read_actor;
mod reading;
mod screen_moment;
mod seen_piece;
mod seen_reader;
mod text_reader;
mod widened_piece;

pub(super) use layer_moment::LayerMoment;
pub(super) use layer_view::flat_view;
pub(super) use layer_view::seen_from;
pub use piece_grip::PieceGrip;
pub(super) use read_actor::{ReadActor, read_actors};
pub(super) use reading::Reading;
pub(super) use screen_moment::ScreenMoment;
pub use seen_piece::SeenPiece;
pub(super) use seen_reader::seen_pieces;
