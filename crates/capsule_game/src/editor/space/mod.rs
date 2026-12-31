//! The screen that is edited, seen from anywhere.

mod handles;
mod piece_gesture;
mod screen_tree;
mod space_view;

use handles::{Handle, PieceHandles};
use piece_gesture::{GestureEnd, PieceGesture, TakenPiece};
pub use screen_tree::ScreenTree;
pub use space_view::{SpaceView, SpaceWork};
