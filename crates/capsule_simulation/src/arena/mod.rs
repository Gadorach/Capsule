//! The place units fight in.

mod arena_error;
mod arena_margins;
mod arena_surfaces;
mod battle_arena;
mod crossing;
mod floor_point;
mod floor_search;
mod obstruction;
mod push;
mod stage_side;
mod standing;
#[cfg(test)]
pub(crate) mod test_arena;

pub use arena_error::ArenaError;
pub use arena_margins::ArenaMargins;
pub use arena_surfaces::ArenaSurfaces;
pub use battle_arena::Arena;
pub use crossing::{Crossing, Surface};
pub use floor_point::FloorPoint;
pub(crate) use floor_search::FloorSearch;
pub use obstruction::Obstruction;
pub(crate) use push::{StageContact, StageSphere};
pub use stage_side::StageSide;
pub(crate) use standing::{Foot, StandingDecor, StandingPlatform, StandingSolid};
