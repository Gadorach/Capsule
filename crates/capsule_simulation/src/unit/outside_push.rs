use glam::Vec3;

/// What pushes a unit from outside until its next movement.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct OutsidePush {
    /// Mean of the movements it is asked for.
    pub(crate) movement: Vec3,
    /// Number of these movements.
    count: u16,
    /// Whether it takes the unit off the floor.
    pub(crate) lifts: bool,
}

impl OutsidePush {
    /// Adds a push, which counts as much as each of those before it.
    pub(crate) fn add(&mut self, movement: Vec3, lifts: bool) {
        self.lifts |= lifts;
        if movement != Vec3::ZERO {
            self.count += 1;
            self.movement = self.movement.lerp(movement, 1.0 / f32::from(self.count));
        }
    }

    /// Whether anything asks for a movement, even when the movements cancel out.
    pub(crate) fn is_felt(&self) -> bool {
        self.count > 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn several_pushes_give_their_mean() {
        let mut push = OutsidePush::default();
        push.add(Vec3::X * 6.0, false);
        push.add(Vec3::ZERO, true);
        push.add(Vec3::X * 2.0, false);
        assert_eq!(push.movement, Vec3::X * 4.0);
        assert!(push.lifts);
    }

    #[test]
    fn pushes_that_cancel_out_are_felt() {
        let mut push = OutsidePush::default();
        push.add(Vec3::ZERO, true);
        assert!(!push.is_felt());
        push.add(Vec3::X, false);
        push.add(-Vec3::X, false);
        assert!(push.is_felt());
        assert_eq!(push.movement, Vec3::ZERO);
    }
}
