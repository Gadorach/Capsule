use std::sync::Arc;

use capsule_content::definition::borg::ClipDefinition;
use capsule_model::animation::AnimationClip;

/// A turn that shows one of the clips made for the sides alone, in degrees.
const SIDE_TURN: f32 = 90.0;

/// A clip of a borg, ready to be played.
#[derive(Debug, Clone, PartialEq)]
pub struct ProfileClip {
    /// How to play it.
    pub definition: ClipDefinition,
    /// Movement of the joints.
    pub animation: Arc<AnimationClip>,
    /// Movements of the joints with the upper body turned, if the clip follows its turn.
    pub turned: Option<TurnedAnimations>,
}

/// The same movement with the upper body turned to a side.
#[derive(Debug, Clone, PartialEq)]
pub struct TurnedAnimations {
    /// Turned to the left.
    pub left: Arc<AnimationClip>,
    /// Turned to the right.
    pub right: Arc<AnimationClip>,
}

impl ProfileClip {
    /// The clip that shows a turn of the upper body, in degrees to the left, and its share of the pose.
    pub(super) fn mixed(&self, torso_turn: f32) -> Option<(&AnimationClip, f32)> {
        let turned = self.turned.as_ref()?;
        let side = if torso_turn < 0.0 {
            &turned.right
        } else {
            &turned.left
        };
        Some((side, (torso_turn.abs() / SIDE_TURN).min(1.0)))
    }
}
