use std::fmt::{self, Formatter};
use std::sync::Arc;

use capsule_content::definition::behaviour::EndCause;
use rhai::{ImmutableString, Map};

use super::{CompiledBehaviour, CompiledPhase};
use crate::script::write_map;

/// Where a projectile is in what it does.
#[derive(Clone, Default)]
pub(in crate::battle::projectile) struct Conduct {
    /// What it does, or nothing for a projectile that only flies.
    pub(super) behaviour: Option<Arc<CompiledBehaviour>>,
    pub(in crate::battle::projectile) phase: ImmutableString,
    /// Ticks since the phase started.
    pub(in crate::battle::projectile) ticks: u32,
    /// Values its expressions keep from one tick to the next.
    pub(super) own: Map,
}

impl fmt::Debug for Conduct {
    /// Writes what changes, all of it.
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let Self {
            behaviour: _,
            phase,
            ticks,
            own,
        } = self;
        write!(formatter, "Conduct {phase:?} {ticks} ")?;
        write_map(own.iter().map(|(name, value)| (name.as_str(), value)), formatter)
    }
}

impl Conduct {
    pub(in crate::battle::projectile) fn waits_for_call(&self) -> bool {
        self.current()
            .is_some_and(|p| p.stock == Some(super::compiled_phase::Stock::Wire))
    }

    pub(in crate::battle::projectile) fn waits_for_ally(&self) -> bool {
        self.current()
            .is_some_and(|p| p.stock == Some(super::compiled_phase::Stock::WaitingRings))
    }

    /// The start of a behaviour.
    pub(in crate::battle::projectile) fn new(behaviour: Option<Arc<CompiledBehaviour>>) -> Self {
        Self {
            behaviour,
            ..Self::default()
        }
    }

    /// Whether something that can end the projectile does not.
    pub(in crate::battle::projectile) fn endures(&self, cause: EndCause) -> bool {
        self.current().is_some_and(|phase| phase.endures.contains(&cause))
    }

    /// Whether it hears what its unit calls.
    pub(in crate::battle::projectile) fn hears_calls(&self) -> bool {
        self.current().is_none_or(|phase| !phase.ignores_calls)
    }

    /// Whether what can pull the projectile does for now, `is_still` telling whether it stays where it is.
    pub(in crate::battle::projectile) fn is_pulled(&self, is_still: bool) -> bool {
        let phase = self.current().and_then(|phase| phase.is_pulled);
        phase.unwrap_or(!is_still)
    }

    /// Whether it needs to see the units.
    pub(in crate::battle::projectile) fn sees_units(&self) -> bool {
        self.behaviour
            .as_ref()
            .is_some_and(|behaviour| behaviour.sees_units)
    }

    fn current(&self) -> Option<&CompiledPhase> {
        self.behaviour.as_ref()?.phase(&self.phase)
    }
}
