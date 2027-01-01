//! A battle: units that act in an arena, tick after tick.

mod battle_error;
mod battle_rules;
mod battle_sights;
mod battle_sound;
mod battle_state;
mod battle_unit;
mod compiled_condition;
mod compiled_routine;
mod crowd;
mod effect;
mod flame_place;
mod foes;
mod footings;
mod force;
mod ground;
pub mod jet;
mod late_sounds;
mod mind;
mod obstacle;
mod orientation;
mod passengers;
mod projectile;
mod shadow_ground;
mod shown_borg;
mod stage_limits;
mod state_digest;
mod strike;
mod tally_keeper;
mod target_choice;
mod target_lock;
mod unit_threads;

pub use battle_error::BattleError;
pub use battle_rules::BattleRules;
pub use battle_sound::BattleSound;
pub use battle_state::{Battle, BattleClock, BattlePhase};
use battle_unit::NewBody;
pub use battle_unit::{BattleUnit, FirstBorg};
pub use effect::{EffectSight, ShownEffect, Viewer};
pub use flame_place::flame_place;
pub use force::{
    BattleEvent, BattleOutcome, BurstState, Forces, Formation, LastBlow, StartPlace, TeamState, UnitOrders,
    UnitSpawn, UnitTally, draw_forces, draw_groups,
};
use ground::Ground;
pub(crate) use mind::Luck;
pub use obstacle::{Debris, Obstacle, ObstaclePhase};
pub use projectile::{Afterglow, Projectile, ShownPiece};
pub(crate) use projectile::{Bystander, PROJECTILE_FIELDS};
pub use shadow_ground::ShadowGround;
pub use shown_borg::ShownBorg;
use state_digest::StateDigest;
pub use unit_threads::UnitThreads;
