use capsule_content::definition::ArrivalDefinition;
use capsule_content::definition::common::DefinitionId;
use glam::Vec3;

use super::growth::{eased, grown};

/// How many times its height a unit loses while its width grows from nothing to the usual one.
const HEIGHT_LOSS: f32 = 19.0;

/// How far a unit that appears is.
#[derive(Debug, Clone, PartialEq)]
pub struct ArrivalState {
    definition: ArrivalDefinition,
    phase: ArrivalPhase,
    /// Ticks left in the phase.
    ticks: u32,
    /// Share of its usual size the unit has.
    size: Vec3,
    /// Whether the unit was already there, as another borg.
    is_change: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ArrivalPhase {
    /// The unit appears.
    Growing,
    /// The unit waits before it becomes a giant.
    Small,
    /// The unit becomes a giant.
    Swelling,
    /// The unit has its usual size.
    Resting,
}

impl ArrivalState {
    /// A unit that starts to appear.
    #[must_use]
    pub fn new(definition: ArrivalDefinition) -> Self {
        Self {
            phase: ArrivalPhase::Growing,
            ticks: definition.growth_ticks,
            size: grown(0.0, HEIGHT_LOSS) * first_size(&definition),
            is_change: false,
            definition,
        }
    }

    /// A unit that was already there and starts to appear as another borg.
    pub(crate) fn of_change(definition: ArrivalDefinition) -> Self {
        Self {
            is_change: true,
            ..Self::new(definition)
        }
    }

    /// Whether the unit was already there, as another borg.
    pub(crate) const fn is_change(&self) -> bool {
        self.is_change
    }

    /// Share of its usual size the unit has.
    #[must_use]
    pub const fn size(&self) -> Vec3 {
        self.size
    }

    /// Share of its usual size the unit has, however it appears.
    pub(crate) fn share_of_size(&self) -> f32 {
        match self.phase {
            ArrivalPhase::Growing => first_size(&self.definition),
            _ => self.size.max_element(),
        }
    }

    /// Whether the unit is small before it becomes a giant.
    #[must_use]
    pub const fn is_giant(&self) -> bool {
        self.definition.giant.is_some()
    }

    /// Whether the unit has shadows: one that becomes a giant has none until it is one.
    pub(crate) fn has_shadows(&self) -> bool {
        !matches!(self.phase, ArrivalPhase::Small | ArrivalPhase::Swelling)
    }

    /// Whether the unit has not finished to appear, its rest and its change into a giant apart.
    pub(crate) fn is_growing(&self) -> bool {
        self.phase == ArrivalPhase::Growing
    }

    /// The colour added to the unit from the next tick, if one starts then.
    pub(crate) fn next_glow(&self) -> Option<&DefinitionId> {
        match (self.phase, &self.definition.giant) {
            (ArrivalPhase::Growing, _) if self.ticks == self.definition.growth_ticks => {
                self.definition.glow.as_ref()
            }
            (ArrivalPhase::Small, Some(giant)) => {
                let glow = giant.glow.as_ref();
                glow.filter(|glow| self.ticks == glow.ticks_left + 1)
                    .map(|glow| &glow.glow)
            }
            _ => None,
        }
    }

    /// Lets a tick pass, and tells whether the unit is still appearing.
    ///
    /// The rest of a unit that is awaited does not go on.
    pub(crate) fn advance(&mut self, is_awaited: bool) -> bool {
        if is_awaited && self.phase == ArrivalPhase::Resting {
            return true;
        }
        self.ticks = self.ticks.saturating_sub(1);
        let giant = self.definition.giant.as_ref();
        self.size = match (self.phase, giant) {
            (ArrivalPhase::Growing, _) => {
                grown(self.share(self.definition.growth_ticks), HEIGHT_LOSS) * first_size(&self.definition)
            }
            (ArrivalPhase::Small, Some(giant)) => Vec3::splat(giant.first_size),
            (ArrivalPhase::Swelling, Some(giant)) => {
                let share = eased(1.0 - self.share(giant.growth_ticks));
                Vec3::splat(giant.first_size + (1.0 - giant.first_size) * (1.0 - share))
            }
            _ => Vec3::ONE,
        };
        if self.ticks > 0 {
            return true;
        }
        let Some((phase, ticks)) = self.next_phase() else {
            return false;
        };
        self.phase = phase;
        self.ticks = ticks;
        true
    }

    fn next_phase(&self) -> Option<(ArrivalPhase, u32)> {
        match (self.phase, &self.definition.giant) {
            (ArrivalPhase::Growing, Some(giant)) => Some((ArrivalPhase::Small, giant.wait_ticks)),
            (ArrivalPhase::Small, Some(giant)) => Some((ArrivalPhase::Swelling, giant.growth_ticks)),
            (ArrivalPhase::Resting, _) => None,
            _ => Some((ArrivalPhase::Resting, self.definition.rest_ticks)),
        }
    }

    /// Share of a number of ticks that is over.
    fn share(&self, ticks: u32) -> f32 {
        1.0 - self.ticks as f32 / ticks.max(1) as f32
    }
}

/// Share of its usual size a unit grows to before it becomes a giant.
fn first_size(definition: &ArrivalDefinition) -> f32 {
    definition.giant.as_ref().map_or(1.0, |giant| giant.first_size)
}

#[cfg(test)]
mod tests {
    use capsule_content::definition::{GiantGlow, GiantGrowth};

    use super::*;

    const GIANT: GiantGrowth = GiantGrowth {
        first_size: 0.5,
        wait_ticks: 3,
        glow: None,
        growth_ticks: 4,
    };

    fn sizes(giant: Option<GiantGrowth>) -> Vec<Vec3> {
        let mut state = ArrivalState::new(ArrivalDefinition {
            growth_ticks: 2,
            glow: None,
            rest_ticks: 5,
            giant,
        });
        let mut sizes = vec![state.size()];
        while state.advance(false) {
            sizes.push(state.size());
        }
        sizes
    }

    #[test]
    fn a_unit_grows_then_rests() {
        let sizes = sizes(None);
        assert_eq!(sizes.len(), 2 + 5);
        assert!(sizes[0].x < sizes[1].x && sizes[0].y > sizes[1].y);
        assert!(sizes[2..].iter().all(|size| *size == Vec3::ONE), "{sizes:?}");
    }

    #[test]
    fn a_unit_that_is_awaited_grows_but_goes_on_resting() {
        let mut state = ArrivalState::new(ArrivalDefinition {
            growth_ticks: 2,
            glow: None,
            rest_ticks: 5,
            giant: None,
        });
        assert!((0..50).all(|_| state.advance(true)));
        assert_eq!(state.size(), Vec3::ONE);
        assert_eq!((0..50).take_while(|_| state.advance(false)).count(), 4);
    }

    #[test]
    fn a_giant_is_small_first() {
        let sizes = sizes(Some(GIANT));
        assert_eq!(sizes.len(), 2 + 3 + 4 + 5);
        assert_eq!(sizes[4], Vec3::splat(0.5));
        assert_eq!(sizes.last(), Some(&Vec3::ONE));
    }

    #[test]
    fn a_giant_has_no_shadow_until_it_has_its_size() {
        let mut state = ArrivalState::new(ArrivalDefinition {
            growth_ticks: 2,
            glow: None,
            rest_ticks: 5,
            giant: Some(GIANT),
        });
        let mut shadows = vec![state.has_shadows()];
        while state.advance(false) {
            shadows.push(state.has_shadows());
        }
        let bare = shadows.iter().filter(|has_shadows| !**has_shadows).count();
        assert_eq!(bare as u32, GIANT.wait_ticks + GIANT.growth_ticks);
        assert!(shadows[0] && shadows.ends_with(&[true; 5]), "{shadows:?}");
    }

    #[test]
    fn a_colour_starts_with_the_growth_and_before_the_end_of_the_wait() {
        let glow = |id: &str| id.parse::<DefinitionId>().expect("a valid identifier");
        let mut state = ArrivalState::new(ArrivalDefinition {
            growth_ticks: 2,
            glow: Some(glow("first")),
            rest_ticks: 5,
            giant: Some(GiantGrowth {
                glow: Some(GiantGlow {
                    glow: glow("giant"),
                    ticks_left: 1,
                }),
                ..GIANT
            }),
        });
        let mut glows = Vec::new();
        loop {
            glows.push(
                state
                    .next_glow()
                    .map(DefinitionId::as_str)
                    .unwrap_or_default()
                    .to_owned(),
            );
            if !state.advance(false) {
                break;
            }
        }
        assert_eq!(glows[..6], ["first", "", "", "giant", "", ""]);
        assert!(glows[6..].iter().all(String::is_empty));
    }
}
