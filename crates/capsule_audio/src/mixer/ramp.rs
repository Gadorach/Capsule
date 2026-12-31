/// A volume that goes to another one at a steady pace.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Ramp {
    value: f32,
    target: f32,
    /// What it changes by at each frame.
    step: f32,
}

impl Ramp {
    /// A volume that does not change.
    pub(super) const fn still(value: f32) -> Self {
        Self {
            value,
            target: value,
            step: 0.0,
        }
    }

    /// Goes to another volume in some frames.
    pub(super) fn go_to(&mut self, target: f32, frames: f32) {
        self.target = target;
        self.step = (target - self.value) / frames.max(1.0);
    }

    /// The same volume once it has reached the end of its way.
    pub(super) const fn settled(self) -> Self {
        Self::still(self.target)
    }

    /// Whether it has reached the end of its way down.
    pub(super) fn is_silent(self) -> bool {
        self.value <= 0.0 && self.target <= 0.0
    }

    /// The volume of the next frame.
    pub(super) fn advance(&mut self) -> f32 {
        let value = self.value;
        let next = value + self.step;
        let is_there = if self.step < 0.0 {
            next <= self.target
        } else {
            next >= self.target
        };
        self.value = if is_there { self.target } else { next };
        value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_volume_reaches_its_target_and_stays_there() {
        let mut ramp = Ramp::still(1.0);
        ramp.go_to(0.0, 4.0);
        let volumes: Vec<_> = (0..6).map(|_| ramp.advance()).collect();
        assert_eq!(volumes, [1.0, 0.75, 0.5, 0.25, 0.0, 0.0]);
        assert!(ramp.is_silent());
        ramp.go_to(1.0, 2.0);
        assert!(!ramp.is_silent());
        let volumes: Vec<_> = (0..4).map(|_| ramp.advance()).collect();
        assert_eq!(volumes, [0.0, 0.5, 1.0, 1.0]);
    }
}
