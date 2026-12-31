//! The trails the weapons of the borgs leave.

mod shown_trails;
mod trail_bindings;
mod trail_call;
mod trail_reader;
mod trail_tables;

pub use shown_trails::ShownTrails;
pub use trail_bindings::TrailBindings;
pub use trail_call::TrailCall;
pub(super) use trail_reader::TrailReader;
pub use trail_tables::TrailTables;
