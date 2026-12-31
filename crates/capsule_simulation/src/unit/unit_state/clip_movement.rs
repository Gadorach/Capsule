use glam::Vec3;

use super::UnitState;

impl UnitState {
    /// Notes where the clip of its body has just taken it, which no later turn of the same tick changes any more.
    pub(crate) fn follow_clip(&mut self) {
        let movement = std::mem::take(&mut self.body.movement) * self.size;
        if !self.body.animation.moves_unit {
            return;
        }
        let way = if self.clip_goes_ahead {
            self.facing
        } else {
            self.heading
        };
        let ahead = way.vector();
        let side = Vec3::new(ahead.z, 0.0, -ahead.x);
        self.clip_step += side * movement.x + Vec3::Y * movement.y + ahead * movement.z;
    }
}
