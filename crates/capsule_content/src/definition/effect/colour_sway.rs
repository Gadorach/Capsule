use serde::{Deserialize, Serialize};

/// Colours that go from one moment of theirs to another and back, more slowly near both.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ColourSway {
    /// First moment, in frames.
    pub from: f32,
    /// Last moment, in frames.
    pub to: f32,
    /// Ticks to go and come back, starting halfway towards the last moment.
    pub ticks: f32,
}

impl ColourSway {
    /// The moment of the colours after some ticks.
    #[must_use]
    pub fn frame(&self, ticks: f32) -> f32 {
        let share = f32::midpoint(libm::sinf(std::f32::consts::TAU * ticks / self.ticks), 1.0);
        self.from + (self.to - self.from) * share
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_go_and_come_back() {
        let sway = ColourSway {
            from: 2.0,
            to: 3.0,
            ticks: 120.0,
        };
        let frames = [0.0, 30.0, 60.0, 90.0].map(|ticks| (sway.frame(ticks) * 10.0).round());
        assert_eq!(frames, [25.0, 30.0, 25.0, 20.0]);
    }
}
