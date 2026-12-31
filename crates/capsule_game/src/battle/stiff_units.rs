use std::collections::BTreeSet;

use capsule_simulation::battle::Battle;
use tracing::warn;

/// The units that nothing moves, which the log tells about once for each thing they do.
#[derive(Debug, Default)]
pub struct StiffUnits {
    told: BTreeSet<(usize, String)>,
}

impl StiffUnits {
    /// Looks at the units after a tick.
    pub fn watch(&mut self, battle: &Battle) {
        for (index, (_, unit)) in battle.units().enumerate() {
            if !unit.is_stiff() {
                continue;
            }
            let state = unit.state();
            let body = &state.body;
            if !self.told.insert((index, body.role.to_string())) {
                continue;
            }
            let playing = body.animation.current();
            warn!(
                borg = %unit.profile().id,
                role = %body.role,
                action = %body.action,
                sequence = ?body.sequence.name,
                clip = ?playing.map(|moment| (&moment.clip, moment.frame)),
                upper = ?state.upper.as_ref().map(|upper| &upper.action),
                health = state.health,
                "a borg is in the pose of its model"
            );
        }
    }
}
