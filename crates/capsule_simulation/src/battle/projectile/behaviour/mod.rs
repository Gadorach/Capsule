//! What the projectiles do besides flying.

mod compiled_behaviour;
mod compiled_phase;
mod conduct;
mod performance;

pub(in crate::battle) use compiled_behaviour::CompiledBehaviour;
use compiled_phase::CompiledPhase;
pub(super) use conduct::Conduct;
pub(in crate::battle) use performance::Performance;
