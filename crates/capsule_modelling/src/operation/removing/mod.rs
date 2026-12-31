//! Operations that take away vertices, edges or faces.

mod delete;
mod delete_kind;
mod dissolve;
mod merge;
mod merge_kind;

pub use delete::Delete;
pub use delete_kind::DeleteKind;
pub use dissolve::Dissolve;
pub use merge::Merge;
pub use merge_kind::MergeKind;
