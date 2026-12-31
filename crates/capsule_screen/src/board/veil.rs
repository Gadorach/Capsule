use glam::Vec3;

/// A colour over the whole screen.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Veil {
    /// Red, green and blue, from 0 to 1.
    pub colour: Vec3,
    /// Share of the screen it hides, from 0 to 1.
    pub opacity: f32,
    /// Whether it has been put since the last tick, nothing joining it to the one before it.
    pub is_new: bool,
    /// What it becomes, if it is changing.
    fade: Option<Fade>,
}

/// How a veil changes.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Fade {
    goal: f32,
    /// Change of the opacity at each tick.
    step: f32,
}

impl Veil {
    /// A veil that does not change.
    #[must_use]
    pub const fn still(colour: Vec3, opacity: f32) -> Self {
        Self {
            colour,
            opacity,
            is_new: true,
            fade: None,
        }
    }

    /// A veil that goes from an opacity to another in some ticks.
    #[must_use]
    pub fn fading(colour: Vec3, [start, goal]: [f32; 2], ticks: u32) -> Self {
        Self {
            colour,
            opacity: start,
            is_new: true,
            fade: Some(Fade {
                goal,
                step: (goal - start) / ticks.max(1) as f32,
            }),
        }
    }

    /// Whether it is changing.
    #[must_use]
    pub const fn is_fading(&self) -> bool {
        self.fade.is_some()
    }

    /// Makes it change by one tick.
    pub(super) fn advance(&mut self) {
        self.is_new = false;
        let Some(fade) = self.fade else {
            return;
        };
        self.opacity += fade.step;
        let is_over = (fade.goal - self.opacity).abs() < fade.step.abs() / 2.0;
        if is_over || fade.step == 0.0 {
            self.opacity = fade.goal;
            self.fade = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_veil_is_new_until_the_next_tick() {
        for mut veil in [
            Veil::still(Vec3::ONE, 1.0),
            Veil::fading(Vec3::ONE, [1.0, 0.0], 8),
        ] {
            assert!(veil.is_new);
            veil.advance();
            assert!(!veil.is_new);
        }
    }

    #[test]
    fn a_veil_reaches_its_goal_in_time() {
        let mut veil = Veil::fading(Vec3::ONE, [0.0, 1.0], 32);
        for _ in 0..31 {
            veil.advance();
        }
        assert!(veil.is_fading());
        veil.advance();
        assert!(!veil.is_fading());
        assert_eq!(veil.opacity, 1.0);
    }
}
