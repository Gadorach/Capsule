use std::sync::Arc;

use glam::Vec3;
use rhai::INT;

use crate::battle::BattleUnit;
use crate::unit::{UnitPose, UnitProfile, UnitState};

/// A unit once it has moved in a tick.
#[derive(Debug, Clone)]
pub(super) struct SeenBody {
    pub(super) profile: Arc<UnitProfile>,
    pub(super) state: UnitState,
    pub(super) pose: Arc<UnitPose>,
    /// Where it has gone in this tick, whatever has moved it.
    pub(super) movement: Vec3,
    /// Where it went in the tick before, whatever moved it.
    pub(super) last_movement: Vec3,
    pub(super) weight: f32,
    pub(super) height: f32,
    pub(super) width: f32,
    pub(super) scale: f32,
    pub(super) is_fighting: bool,
    /// Number of buttons and directions that have just been pressed for it.
    pub(super) presses: INT,
}

impl SeenBody {
    /// Copies a unit.
    pub(super) fn new(unit: &BattleUnit) -> Self {
        let body = &unit.profile().borg.body;
        Self {
            profile: Arc::clone(unit.profile()),
            state: unit.state().clone(),
            pose: unit.shared_pose(),
            movement: unit.movement(),
            last_movement: unit.last_movement(),
            weight: body.weight,
            height: body.height,
            width: body.width,
            scale: unit.state().size,
            is_fighting: unit.is_fighting(),
            presses: unit.press_count(),
        }
    }

    /// Whether something can keep hold of it, which neither a burst nor a partner lets it do.
    pub(super) fn can_be_held(&self) -> bool {
        self.is_fighting
            && !self.state.is_bursting
            && self.state.partner.is_none()
            && !self.is_nowhere()
            && !self.state.was_waited_for
    }

    /// Whether it is on its way from one place to another without being at either.
    pub(super) fn is_nowhere(&self) -> bool {
        let mut layers = self.state.layers();
        layers.any(|layer| layer.is_hidden && layer.is_passing && layer.passes_walls)
    }

    /// Whether something pushes it, be it another body or the stage.
    pub(super) fn is_crowded(&self) -> bool {
        self.state.crowding != Vec3::ZERO
            || self.state.touches_obstacle
            || !self.state.touched_units.is_empty()
    }

    /// The transform of a joint, or the one of the whole unit when it does not have it.
    pub(super) fn joint(&self, slot: INT) -> glam::Affine3A {
        self.pose.joint(usize::try_from(slot).ok())
    }

    /// Where a joint is.
    pub(super) fn joint_place(&self, slot: INT) -> Vec3 {
        self.joint(slot).translation.into()
    }
}
