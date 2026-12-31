//! What the machine knows about a borg when it plays it.

mod attack_odds;
mod attack_tactics;
mod borg_tactics;

pub use attack_odds::AttackOdds;
pub use attack_tactics::{AttackAim, AttackKind, AttackPress, AttackTactics};
pub use borg_tactics::BorgTactics;
