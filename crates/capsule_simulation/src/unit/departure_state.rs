use capsule_content::definition::DepartureDefinition;
use capsule_content::definition::common::DefinitionId;
use glam::Vec3;

use super::growth::grown;

/// How many times its height a unit gains while its width shrinks from the usual one to nothing.
const HEIGHT_GAIN: f32 = 4.0;

/// How far a unit that leaves the battle is.
#[derive(Debug, Clone, PartialEq)]
pub struct DepartureState {
    definition: DepartureDefinition,
    /// Ticks left before it is away.
    ticks: u32,
}

impl DepartureState {
    /// A unit that starts to leave.
    #[must_use]
    pub const fn new(definition: DepartureDefinition) -> Self {
        Self {
            ticks: definition.ticks,
            definition,
        }
    }

    /// Share of its usual size the unit has.
    #[must_use]
    pub fn size(&self) -> Vec3 {
        grown(
            self.ticks as f32 / self.definition.ticks.max(1) as f32,
            HEIGHT_GAIN,
        )
    }

    /// The colour added to the unit from the next tick, if one starts then.
    pub(crate) fn next_glow(&self) -> Option<&DefinitionId> {
        let glow = self.definition.glow.as_ref();
        glow.filter(|_| self.ticks == self.definition.ticks)
    }

    /// Lets a tick pass, and tells whether the unit is still there.
    pub(crate) const fn advance(&mut self) -> bool {
        self.ticks = self.ticks.saturating_sub(1);
        self.ticks > 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_unit_that_leaves_gets_thin_and_tall_until_it_is_away() {
        let mut departure = DepartureState::new(DepartureDefinition {
            ticks: 20,
            glow: None,
        });
        assert_eq!(departure.size(), Vec3::ONE);
        let sizes: Vec<_> = std::iter::from_fn(|| departure.advance().then(|| departure.size())).collect();
        assert_eq!(sizes.len(), 19);
        assert!(sizes.is_sorted_by(|before, after| before.x > after.x && before.y < after.y));
        assert!((departure.size() - Vec3::new(0.1, 4.6, 0.1)).length() < 1e-5);
    }
}
