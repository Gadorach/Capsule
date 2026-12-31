//! How the controller of a player vibrates.

mod rumble_definition;
mod strike_rumble;

pub use rumble_definition::{RumbleDefinition, RumblePattern, RumbleStep};
pub use strike_rumble::StrikeRumble;
