use capsule_content::definition::{RulesDefinition, WedgeDefinition};

use super::{KeptBodies, KeptBody, Pile};
use crate::arena::{Arena, StageContact, StageSphere};
use crate::battle::{BattleUnit, Projectile};
use crate::unit::UnitId;

/// Keeps the bodies inside the stage, once all of them have moved and pushed one another.
pub(in crate::battle) struct StageKeeper<'a> {
    arena: &'a Arena,
    wedge: WedgeDefinition,
    /// Weight from which nothing moves a body.
    immovable_weight: f32,
}

impl<'a> StageKeeper<'a> {
    pub(in crate::battle) const fn new(arena: &'a Arena, rules: &RulesDefinition) -> Self {
        Self {
            arena,
            wedge: rules.wedge,
            immovable_weight: rules.immovable_weight,
        }
    }

    /// Pushes what has been shot out of the walls and of the ceilings, where they keep it out.
    pub(in crate::battle) fn keep_shots(&self, shots: &mut [Projectile]) {
        for shot in shots {
            let start = shot.position;
            for sphere in shot.stage_spheres() {
                let pushed = StageSphere {
                    centre: sphere.centre + shot.position - start,
                    ..sphere
                };
                shot.push(StageContact::new(self.arena, &pushed).movement());
            }
            shot.wall_push = shot.position - start;
        }
    }

    /// Pushes the units out of the walls and of the ceilings, then puts them back on the floor and between the sides.
    ///
    /// Something pulls the units of each pair of `pulled` to one another.
    pub(in crate::battle) fn keep_units(&self, units: &mut [BattleUnit], pulled: &[[UnitId; 2]]) {
        let bodies = units
            .iter()
            .map(|unit| KeptBody::new(unit, self.immovable_weight));
        let mut bodies = KeptBodies(bodies.collect());
        for unit in 0..units.len() {
            for number in 0..bodies.0[unit].spheres.len() {
                let contact = StageContact::new(self.arena, &bodies.0[unit].sphere(number));
                bodies.take(unit, &contact);
            }
        }
        for pair in pulled {
            bodies.push_together(pair.map(|unit| unit.0));
        }
        for (unit, body) in units.iter_mut().zip(&bodies.0) {
            unit.lean_on_stage(body.movement);
        }
        self.raise(units, &mut bodies);
        for unit in 0..units.len() {
            if bodies.0[unit].touches_ceiling {
                self.squeeze(units, &bodies, unit);
            }
        }
        for (unit, body) in units.iter_mut().zip(&bodies.0) {
            unit.end_movement(self.arena, body, self.wedge);
        }
    }

    /// Puts the units that something has pushed back on what they stand on.
    fn raise(&self, units: &mut [BattleUnit], bodies: &mut KeptBodies) {
        for (index, unit) in units.iter_mut().enumerate() {
            let body = &bodies.0[index];
            let carrier = body.carrier.map(|carrier| bodies.0[carrier].movement.y);
            let perch = body.perch.map(|perch| perch + carrier.unwrap_or_default());
            bodies.0[index].rise = unit.raise(self.arena, perch);
        }
    }

    /// Makes the units between a ceiling and the floor short enough for the room there is.
    fn squeeze(&self, units: &mut [BattleUnit], bodies: &KeptBodies, unit: usize) {
        let Some(pile) = Pile::under(bodies, unit) else {
            return;
        };
        let mut above = units[unit].ceiling(self.arena);
        let mut rooms = Vec::with_capacity(pile.units.len());
        for &unit in &pile.units {
            let feet = units[unit].state().feet().y;
            rooms.push(above - feet);
            above = feet;
        }
        let sizes: Vec<_> = pile.units.iter().map(|&unit| units[unit].state().size).collect();
        for (&unit, share) in pile.units.iter().zip(pile.shares(&sizes, &rooms)) {
            units[unit].shrink(share);
        }
    }
}
