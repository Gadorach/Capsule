//! What the keys change in the text of a script.

mod commenting;
mod indentation;
mod search;
mod selection;
mod text_change;
mod typing;

pub use commenting::toggle_comment;
pub use indentation::{INDENTATION, indent, new_line, outdent};
pub use search::Search;
pub use selection::Selection;
pub use text_change::TextChange;
pub use typing::{erased, typed};
