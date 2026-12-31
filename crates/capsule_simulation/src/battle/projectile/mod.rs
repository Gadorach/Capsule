//! What the units shoot, from the moment it leaves until nothing is left of it.

mod afterglow;
mod alteration;
mod beam_shape;
mod behaviour;
mod departure;
mod launch;
mod leaving;
mod legacy;
mod lob;
mod piece_state;
mod projectile_fields;
mod projectile_host;
mod projectile_look;
mod projectile_phase;
mod projectile_sight;
mod projectile_state;
mod pull;
mod ray;
mod runners;
mod shown_piece;
mod solidity;
mod strand;
mod surroundings;

pub use afterglow::Afterglow;
pub(super) use behaviour::{CompiledBehaviour, Performance};
pub(super) use launch::Launch;
use leaving::Leaving;
pub(super) use legacy::Legacy;
pub(crate) use projectile_fields::PROJECTILE_FIELDS;
pub(super) use projectile_host::ProjectileHost;
pub(super) use projectile_sight::ProjectileSight;
pub use projectile_state::Projectile;
pub(super) use pull::Pull;
pub use shown_piece::ShownPiece;
pub(crate) use surroundings::Bystander;
pub(super) use surroundings::{Shove, Surroundings};
