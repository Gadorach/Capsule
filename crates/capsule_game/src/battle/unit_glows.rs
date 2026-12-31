use std::collections::BTreeMap;

use capsule_content::definition::GlowDefinition;
use capsule_content::definition::common::DefinitionId;
use capsule_simulation::battle::{Battle, BattleEvent};
use capsule_simulation::unit::{GlowManner, GlowRequest, UnitId};
use glam::Vec3;
use tracing::warn;

/// The colours added to the units for a moment.
#[derive(Debug)]
pub(super) struct UnitGlows {
    definitions: BTreeMap<DefinitionId, GlowDefinition>,
    units: BTreeMap<UnitId, UnitGlow>,
}

/// What is added to the colours of a unit.
#[derive(Debug, Clone, Default)]
struct UnitGlow {
    front: Option<RunningGlow>,
    /// Seen while there is no other.
    back: Option<RunningGlow>,
    colour: Vec3,
    /// What it was a tick ago.
    previous: Vec3,
}

/// A colour that changes.
#[derive(Debug, Clone)]
struct RunningGlow {
    definition: GlowDefinition,
    /// Ticks since its start, or since it was at its first key for the last time.
    time: f32,
}

impl UnitGlows {
    pub(super) const fn new(definitions: BTreeMap<DefinitionId, GlowDefinition>) -> Self {
        Self {
            definitions,
            units: BTreeMap::new(),
        }
    }

    /// Follows what has happened in the last tick of a battle, and lets it pass for the colours.
    pub(super) fn advance(&mut self, battle: &Battle) {
        for event in battle.events() {
            match event {
                BattleEvent::Arrived { unit } => {
                    self.units.remove(unit);
                }
                BattleEvent::Glowed { unit, request } => self.start(*unit, request),
                _ => {}
            }
        }
        for (&id, glow) in &mut self.units {
            let pace = battle.unit(id).map_or(1.0, |unit| unit.glow_pace(battle.rules()));
            glow.advance(pace);
        }
    }

    /// What is added to the colours of a unit between the last two ticks, `share` going from 0 to 1.
    pub(super) fn colour(&self, unit: UnitId, share: f32) -> Vec3 {
        let glow = self.units.get(&unit);
        glow.map_or(Vec3::ZERO, |glow| glow.previous.lerp(glow.colour, share))
    }

    fn start(&mut self, unit: UnitId, request: &GlowRequest) {
        let Some(definition) = self.definitions.get(&request.glow) else {
            warn!(glow = %request.glow, "a unit asks for a colour that does not exist");
            return;
        };
        let glow = self.units.entry(unit).or_default();
        let place = match request.manner {
            GlowManner::AtOnce => &mut glow.front,
            GlowManner::Afterwards if glow.front.is_some() => return,
            GlowManner::Afterwards => &mut glow.front,
            GlowManner::Behind => &mut glow.back,
        };
        *place = Some(RunningGlow {
            definition: definition.clone(),
            time: 0.0,
        });
    }
}

impl UnitGlow {
    fn advance(&mut self, pace: f32) {
        self.previous = self.colour;
        // Both go on, and the last tick of the one in front still hides the other.
        let back = go_on(&mut self.back, pace);
        let front = go_on(&mut self.front, pace);
        self.colour = front.or(back).unwrap_or_default();
    }
}

/// Lets some ticks pass for a colour, which it forgets at its end, and gives what it was before.
fn go_on(glow: &mut Option<RunningGlow>, ticks: f32) -> Option<Vec3> {
    let colour = glow.as_mut()?.next(ticks);
    if colour.is_none() {
        *glow = None;
    }
    Some(colour.unwrap_or_default())
}

impl RunningGlow {
    /// The colour at this moment, then lets some ticks pass; nothing once it is over.
    fn next(&mut self, ticks: f32) -> Option<Vec3> {
        let keys = &self.definition.keys;
        let last = keys.last()?;
        if self.time >= last.tick {
            let first = keys.get(self.definition.repeats_from?)?;
            let length = last.tick - first.tick;
            if length <= 0.0 {
                return Some(last.colour.into());
            }
            self.time = first.tick + (self.time - first.tick) % length;
        }
        let to = keys.iter().position(|key| self.time < key.tick)?;
        let from = to.saturating_sub(1);
        let (from, to) = (keys[from], keys[to]);
        let length = to.tick - from.tick;
        let share = if length > 0.0 {
            ((self.time - from.tick) / length).max(0.0)
        } else {
            0.0
        };
        self.time += ticks;
        Some(Vec3::from(from.colour).lerp(to.colour.into(), share))
    }
}

#[cfg(test)]
mod tests {
    use capsule_content::definition::GlowKey;

    use super::*;

    fn glow(keys: &[(f32, f32)], repeats_from: Option<usize>) -> Option<RunningGlow> {
        let keys = keys.iter().map(|&(tick, light)| GlowKey {
            tick,
            colour: [light; 3],
        });
        Some(RunningGlow {
            definition: GlowDefinition {
                keys: keys.collect(),
                repeats_from,
            },
            time: 0.0,
        })
    }

    /// Red of a unit at each of the next ticks.
    fn reds(glow: &mut UnitGlow, pace: f32, ticks: usize) -> Vec<f32> {
        let mut next = || {
            glow.advance(pace);
            glow.colour.x
        };
        (0..ticks).map(|_| next()).collect()
    }

    #[test]
    fn a_colour_goes_through_its_keys_then_leaves() {
        let mut unit = UnitGlow {
            front: glow(&[(0.0, 1.0), (4.0, 0.0), (6.0, 0.5)], None),
            ..UnitGlow::default()
        };
        assert_eq!(
            reds(&mut unit, 1.0, 8),
            [1.0, 0.75, 0.5, 0.25, 0.0, 0.25, 0.0, 0.0]
        );
        assert!(unit.front.is_none());
    }

    #[test]
    fn a_colour_can_come_back_for_ever() {
        let mut unit = UnitGlow {
            front: glow(&[(0.0, 1.0), (2.0, 0.0), (4.0, 0.5)], Some(1)),
            ..UnitGlow::default()
        };
        assert_eq!(
            reds(&mut unit, 1.0, 8),
            [1.0, 0.5, 0.0, 0.25, 0.0, 0.25, 0.0, 0.25]
        );
    }

    #[test]
    fn a_colour_waits_with_the_unit() {
        let mut unit = UnitGlow {
            front: glow(&[(0.0, 1.0), (1.0, 1.0)], None),
            ..UnitGlow::default()
        };
        assert_eq!(reds(&mut unit, 0.0, 3), [1.0; 3]);
        assert_eq!(reds(&mut unit, 1.0, 2), [1.0, 0.0]);
    }

    #[test]
    fn the_colour_in_front_hides_the_other() {
        let mut unit = UnitGlow {
            front: glow(&[(0.0, 1.0), (2.0, 1.0)], None),
            back: glow(&[(0.0, 0.5), (1.0, 0.5)], Some(0)),
            ..UnitGlow::default()
        };
        assert_eq!(reds(&mut unit, 1.0, 5), [1.0, 1.0, 0.0, 0.5, 0.5]);
    }
}
