use capsule_model::skeleton::hanging::{ChainMoment, ChainState};
use glam::Vec3;

use crate::arena::Arena;
use crate::unit::{UnitPose, UnitProfile, UnitState};

/// The joints of a unit that hang and swing as it moves.
#[derive(Debug, Clone, Default)]
pub(super) struct HangingJoints {
    /// Its chains, in the order of its profile.
    chains: Vec<ChainState>,
    /// Where the unit was at the last tick.
    position: Vec3,
}

/// What the joints that hang follow.
#[derive(Debug, Clone, Copy)]
pub(super) struct HangingSurroundings<'a> {
    pub(super) profile: &'a UnitProfile,
    pub(super) state: &'a UnitState,
    pub(super) arena: &'a Arena,
    /// Whether a hit stops the unit.
    pub(super) is_stopped: bool,
}

impl HangingJoints {
    /// Lets a tick pass, and gives the joints that hang their places in the pose.
    pub(super) fn follow(&mut self, pose: &mut UnitPose, surroundings: HangingSurroundings) {
        let HangingSurroundings {
            profile,
            state,
            arena,
            is_stopped,
        } = surroundings;
        self.chains.resize_with(profile.chains.len(), ChainState::default);
        let ground = |place: Vec3| {
            let highest = place.y + profile.borg.body.height;
            arena
                .floor_at(place.x, place.z, highest)
                .height
                .min(state.position.y)
        };
        let moment = ChainMoment {
            size: pose.placement.matrix3.x_axis.length(),
            movement: state.position - self.position,
            is_airborne: !state.grounded,
            is_held: is_stopped,
            ground: &ground,
        };
        for (state, chain) in self.chains.iter_mut().zip(&profile.chains) {
            state.follow(chain, &mut pose.pose, &moment);
        }
        self.position = state.position;
    }

    /// Moves them with the unit when something pushes it.
    pub(super) fn shift(&mut self, movement: Vec3) {
        self.position += movement;
        self.chains.iter_mut().for_each(|chain| chain.shift(movement));
    }

    /// Leaves them where the next pose puts them.
    pub(super) fn reset(&mut self) {
        self.chains.clear();
    }
}
