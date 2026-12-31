use std::sync::Arc;

use capsule_model::skeleton::{Joint, Skeleton};
use tracing::warn;

use super::BattleUnit;

/// Least joints of a body that has limbs, and the share of them that are as the model has them in a pose that is none.
const LEAST_JOINTS: usize = 10;
const STIFF_SHARE: f32 = 0.9;
/// Difference under which a joint is as the model has it.
const STILL: f32 = 1e-3;
/// Role of what a borg plays when nothing else moves it.
const STAND_ROLE: &str = "idle";

/// Units that nothing moves.
impl BattleUnit {
    /// Whether its body, if it has limbs, is as its model has it instead of being moved by a clip.
    #[must_use]
    pub fn is_stiff(&self) -> bool {
        let skeleton = &self.profile().skeleton;
        let placed = self.pose().pose.joints();
        let still = limbs(skeleton).filter(|&(index, holder, joint)| {
            let rest = Joint::transform(joint.translation, joint.rotation, joint.scale);
            let places = [holder, index].map(|joint| placed.get(joint).copied().unwrap_or_default());
            (places[0].inverse() * places[1]).abs_diff_eq(rest, STILL)
        });
        let count = limbs(skeleton).count();
        count >= LEAST_JOINTS && still.count() as f32 >= STIFF_SHARE * count as f32
    }

    /// Makes the unit stand when it has become another borg that has no movement for what it does.
    pub(super) fn stand_in(&mut self) {
        let profile = Arc::clone(&self.spawn.profile);
        let state = self.scope.unit_mut();
        if state.body.animation.current().is_some() || !profile.can_play(STAND_ROLE) {
            return;
        }
        warn!(borg = %profile.id, action = %state.body.action, "a borg has no movement for what it does once it has changed");
        state.body.wanted_sequence = Some(STAND_ROLE.into());
        self.start_wanted();
    }
}

/// The joints of a body that follow another one, with their positions and those of the ones they follow.
fn limbs(skeleton: &Skeleton) -> impl Iterator<Item = (usize, usize, &Joint)> {
    let body = skeleton.joints.first().map(|joint| joint.part);
    let joints = skeleton.joints.iter().enumerate();
    let joints = joints.filter(move |(_, joint)| Some(joint.part) == body);
    joints.filter_map(|(index, joint)| Some((index, joint.parent?, joint)))
}
