use std::num::NonZeroU32;

use serde::{Deserialize, Serialize};

/// Sizes the flames of a jet have in turn, along their axes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JetFlicker {
    /// The sizes.
    pub sizes: Vec<[f32; 3]>,
    /// Ticks each one lasts.
    pub ticks: NonZeroU32,
}

impl JetFlicker {
    /// The size of the flame at some position in a jet, which is one tick ahead of the flame before it.
    #[must_use]
    pub fn size(&self, tick: usize, flame: usize) -> [f32; 3] {
        let step = (tick + flame) / self.ticks.get() as usize;
        let mut sizes = self.sizes.iter().cycle();
        let size = sizes.nth(step % self.sizes.len().max(1));
        size.copied().unwrap_or([1.0; 3])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flame_is_ahead_of_the_one_before_it() {
        let (wide, long) = ([1.0, 0.5, 1.0], [0.5, 1.0, 0.5]);
        let flicker = JetFlicker {
            sizes: vec![wide, long],
            ticks: NonZeroU32::new(2).expect("two ticks"),
        };
        let first: Vec<_> = (0..5).map(|tick| flicker.size(tick, 0)).collect();
        assert_eq!(first, [wide, wide, long, long, wide]);
        assert_eq!(flicker.size(1, 1), long);
    }
}
