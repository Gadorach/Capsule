//! What tells that two computers have the same game.

mod difference;
mod fingerprint_data;
mod label;

pub use difference::Difference;
pub use fingerprint_data::Fingerprint;
pub use label::{Label, LabelError};
