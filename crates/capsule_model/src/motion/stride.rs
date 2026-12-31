use glam::Vec3;

/// How much longer than the previous one a movement can suddenly become, as a share of the previous one.
const LARGEST_CHANGE: f32 = 1.5;

/// How far something has gone in the last tick, which tells a movement from a jump.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Stride {
    step: Vec3,
    is_jump: bool,
}

impl Stride {
    /// Something that has just appeared, and comes from nowhere.
    pub const APPEARED: Self = Self {
        step: Vec3::ZERO,
        is_jump: true,
    };

    /// The next movement, by a `step`, a step up to `free` always being a movement.
    ///
    /// A longer one is a jump, unless what moves was already about as fast in the same direction.
    #[must_use]
    pub fn next(self, step: Vec3, free: f32) -> Self {
        let change = (step - self.step).length();
        let largest = free.max(self.step.length() * LARGEST_CHANGE);
        Self {
            step,
            is_jump: step.length() > free && change > largest,
        }
    }

    /// Whether nothing was between the place before the last tick and the one after it.
    #[must_use]
    pub const fn is_jump(self) -> bool {
        self.is_jump
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FREE: f32 = 10.0;

    fn jumps(steps: &[f32]) -> Vec<bool> {
        let mut stride = Stride::default();
        let steps = steps.iter().map(|step| {
            stride = stride.next(Vec3::X * *step, FREE);
            stride.is_jump()
        });
        steps.collect()
    }

    #[test]
    fn a_sudden_long_step_is_a_jump() {
        assert_eq!(jumps(&[2.0, 2.0, 640.0, 2.0]), [false, false, true, false]);
        assert_eq!(jumps(&[-2.0, 640.0]), [false, true]);
    }

    #[test]
    fn something_fast_moves() {
        assert_eq!(jumps(&[8.0, 16.0, 30.0, 30.0, 20.0]), [false; 5]);
        assert_eq!(jumps(&[30.0, 30.0, -30.0]), [true, false, true]);
    }
}
