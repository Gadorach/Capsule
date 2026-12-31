use capsule_content::definition::RovingDefinition;
use capsule_simulation::arena::Arena;
use glam::Vec3;

use super::RovingSubject;

/// What a camera that goes around by itself knows of a battle.
#[derive(Debug, Clone)]
pub struct RovingScene<'a> {
    /// Where the battle is.
    pub arena: &'a Arena,
    /// The units, in the order of the battle.
    pub subjects: Vec<RovingSubject>,
}

impl RovingScene<'_> {
    /// Height of the floor under an eye that sees a unit.
    pub(super) fn floor_under(&self, eye: Vec3, subject: &RovingSubject) -> f32 {
        self.arena.floor_at(eye.x, eye.z, eye.y + subject.height).height
    }

    /// Lifts an eye that is too near the floor, and tells whether it can see a place from there.
    pub(super) fn sees(
        &self,
        eye: &mut Vec3,
        focus: Vec3,
        subject: &RovingSubject,
        rules: &RovingDefinition,
    ) -> bool {
        let lowest = self.floor_under(*eye, subject) + rules.floor_margin;
        eye.y = eye.y.max(lowest);
        let is_there =
            self.arena.is_near(*eye, rules.side_margin) && eye.y <= self.arena.top() + rules.top_margin;
        // Nothing is known of what is beyond the sides of the stage.
        let is_hidden = self.arena.is_inside(focus)
            && self.arena.is_inside(*eye)
            && self.arena.crossing(focus, *eye).is_some();
        is_there && !is_hidden
    }
}
