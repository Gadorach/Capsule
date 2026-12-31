//! Bounds-checked reads over raw game data.

mod byte_view;
mod out_of_bounds;

pub use byte_view::ByteView;
pub use out_of_bounds::OutOfBounds;
