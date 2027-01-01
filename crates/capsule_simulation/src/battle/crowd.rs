use glam::Vec3;

use super::BattleUnit;
use super::projectile::Projectile;
use crate::arena::Arena;
use crate::contact::ConvexVolume;
use crate::unit::{CarrierId, Ride, UnitId};

/// Smallest weight a body counts for.
const LEAST_WEIGHT: f32 = 1.0;

/// Keeps what is solid from going through each other.
pub(super) struct Crowd<'a> {
    pub(super) arena: &'a Arena,
    /// Weight from which nothing pushes a body.
    pub(super) immovable_weight: f32,
}

impl Crowd<'_> {
    /// Pushes apart every two units that touch, each volume of the first one then the next one.
    ///
    /// The last volume of a body goes first.
    pub(super) fn separate(&self, units: &mut [BattleUnit]) {
        let mut bodies = self.bodies(units, &[]);
        for unit in units.iter_mut() {
            unit.leave_others();
        }
        for index in 0..bodies.len() {
            let (before, others) = bodies.split_at_mut(index + 1);
            let body = &mut before[index];
            for number in (0..body.volumes.len()).rev() {
                for (other, second) in (index + 1..).zip(others.iter_mut()) {
                    if let Some(pushes) = self.part_volume(number, body, second) {
                        for (unit, leaning, push) in [(index, other, pushes[0]), (other, index, pushes[1])] {
                            units[unit].push(push);
                            units[unit].lean_on(UnitId(leaning), push);
                        }
                    }
                }
            }
        }
    }

    /// Pushes apart what has been shot from the units and from each other, where it is solid.
    pub(super) fn separate_shots(&self, units: &mut [BattleUnit], shots: &mut [Projectile]) {
        let solids = shots.iter().enumerate();
        let solids = solids.map(|(index, shot)| (index, CrowdBody::of_shot(shot)));
        let mut solids: Vec<_> = solids.filter(|(_, body)| !body.volumes.is_empty()).collect();
        if solids.is_empty() {
            return;
        }
        let mut bodies = self.bodies(units, shots);
        for number in 0..solids.len() {
            let (before, others) = solids.split_at_mut(number);
            let (index, solid) = &mut others[0];
            for (unit, body) in units.iter_mut().zip(&mut bodies) {
                if let Some([push, other]) = self.part(body, solid) {
                    unit.push(push);
                    unit.lean_on_shot(push);
                    shots[*index].push(other);
                }
            }
            for (first, body) in before {
                if let Some([push, other]) = self.part(body, solid) {
                    shots[*first].push(push);
                    shots[*index].push(other);
                }
            }
        }
    }

    /// Pushes the units out of what stands on the stage, which never moves.
    pub(super) fn clear(&self, units: &mut [BattleUnit]) {
        if self.arena.standing().is_empty() {
            return;
        }
        for unit in units.iter_mut().filter(|unit| unit.is_solid()) {
            let mut parts = unit.wall_volumes();
            let ride = unit.state().ride;
            self.clear_parts(&mut parts, ride, |push| {
                unit.push(push);
                unit.lean_on_obstacle(push);
            });
        }
    }

    /// Pushes what has been shot out of what stands on the stage, where it keeps it out.
    pub(super) fn clear_shots(&self, shots: &mut [Projectile]) {
        if self.arena.standing().is_empty() {
            return;
        }
        for shot in shots {
            let mut parts = shot.wall_volumes();
            self.clear_parts(&mut parts, None, |push| shot.push(push));
        }
    }

    /// Pushes the parts of a body out of what stands on the stage, `move_body` moving the body itself.
    ///
    /// What the body stands on does not push it.
    fn clear_parts(&self, parts: &mut [ConvexVolume], ride: Option<Ride>, mut move_body: impl FnMut(Vec3)) {
        if parts.is_empty() {
            return;
        }
        let solids = self.arena.standing().iter();
        for solid in solids.flat_map(|solid| {
            let ride = ride.filter(|ride| ride.carrier == CarrierId::Solid(solid.number));
            solid.volumes_around(ride.map(|ride| ride.platform))
        }) {
            for part in 0..parts.len() {
                if let Some(push) = solid.push(&parts[part]) {
                    move_body(push);
                    parts.iter_mut().for_each(|part| part.shift(push));
                }
            }
        }
    }

    /// Pushes apart two bodies that touch and tells how far, the first one then the second one.
    fn part(&self, first: &mut CrowdBody, second: &mut CrowdBody) -> Option<[Vec3; 2]> {
        let numbers = (0..first.volumes.len()).rev();
        let pushes = numbers.filter_map(|number| self.part_volume(number, first, second));
        pushes.reduce(sum)
    }

    /// Pushes a volume of a body and those of another one apart, each of them where the one before has left it.
    fn part_volume(&self, number: usize, first: &mut CrowdBody, second: &mut CrowdBody) -> Option<[Vec3; 2]> {
        let share = self.first_share(first.weight, second.weight);
        let others = (0..second.volumes.len()).rev();
        let pushes = others.filter_map(|other| {
            if first.stands_on(second, other) || second.stands_on(first, number) {
                return None;
            }
            let push = first.volumes[number].part(&second.volumes[other])?;
            let pushes = [-push * share, push * (1.0 - share)];
            first.shift(pushes[0]);
            second.shift(pushes[1]);
            Some(pushes)
        });
        pushes.reduce(sum)
    }

    /// Share of a push the first of two bodies takes.
    fn first_share(&self, first: f32, second: f32) -> f32 {
        let is_immovable = |weight: f32| weight >= self.immovable_weight;
        match (is_immovable(first), is_immovable(second)) {
            (true, false) => 0.0,
            (false, true) => 1.0,
            _ => second / (first + second),
        }
    }

    /// What the units oppose to the others, some of them standing on something that has been shot.
    fn bodies(&self, units: &[BattleUnit], shots: &[Projectile]) -> Vec<CrowdBody> {
        let bodies = units.iter().enumerate();
        bodies
            .map(|(index, unit)| CrowdBody {
                support: support(units, shots, unit),
                ..CrowdBody::of_unit(UnitId(index), unit, self.immovable_weight)
            })
            .collect()
    }
}

/// How far two bodies have been pushed by two contacts.
fn sum(first: [Vec3; 2], second: [Vec3; 2]) -> [Vec3; 2] {
    [first[0] + second[0], first[1] + second[1]]
}

/// What a unit stands on, by its number among what pushes the others.
fn support(units: &[BattleUnit], shots: &[Projectile], unit: &BattleUnit) -> Option<(CarrierId, usize)> {
    let ride = unit.state().ride?;
    let number = match ride.carrier {
        CarrierId::Unit(id) => {
            let borg = &units.get(id.0)?.profile().borg;
            let platform = borg.carry_volumes.get(ride.platform)?;
            borg.push_volumes.iter().position(|volume| volume == platform)?
        }
        CarrierId::Shot(number) => {
            let shot = shots.iter().find(|shot| shot.number == number)?;
            shot.pushing_platform(ride.platform)?
        }
        CarrierId::Solid(_) => return None,
    };
    Some((ride.carrier, number))
}

/// What a unit or something that has been shot opposes to the others.
struct CrowdBody {
    id: CarrierId,
    weight: f32,
    /// What it stands on and the number of the volume it stands on, which does not push it.
    support: Option<(CarrierId, usize)>,
    /// Nothing once it has left, while it is a part of another unit, or while it goes through the others.
    volumes: Vec<ConvexVolume>,
}

impl CrowdBody {
    /// A unit that stands still weighs `immovable_weight` at least.
    fn of_unit(id: UnitId, unit: &BattleUnit, immovable_weight: f32) -> Self {
        let least = if unit.is_still {
            immovable_weight
        } else {
            LEAST_WEIGHT
        };
        Self {
            id: CarrierId::Unit(id),
            support: None,
            weight: unit.profile().borg.body.weight.max(least),
            volumes: if unit.is_solid() {
                unit.push_volumes()
            } else {
                Vec::new()
            },
        }
    }

    fn of_shot(shot: &Projectile) -> Self {
        Self {
            id: CarrierId::Shot(shot.number),
            support: None,
            weight: shot.weight.max(LEAST_WEIGHT),
            volumes: shot.push_volumes(),
        }
    }

    /// Whether the body stands on a volume of another one.
    fn stands_on(&self, other: &Self, number: usize) -> bool {
        self.support == Some((other.id, number))
    }

    fn shift(&mut self, movement: Vec3) {
        for volume in &mut self.volumes {
            volume.shift(movement);
        }
    }
}

#[cfg(test)]
mod tests {
    use capsule_content::definition::StageBounds;
    use capsule_content::definition::borg::combat::{Shape, Volume};
    use capsule_model::collision::CollisionMesh;
    use glam::Affine3A;

    use super::*;
    use crate::arena::{ArenaMargins, ArenaSurfaces};

    fn arena() -> Arena {
        Arena::new(ArenaSurfaces {
            floor: CollisionMesh::default(),
            walls: CollisionMesh::default(),
            ceiling: CollisionMesh::default(),
            bounds: StageBounds {
                minimum: [0.0; 3],
                maximum: [0.0; 3],
            },
            margins: ArenaMargins {
                units: 0.0,
                shots: 0.0,
                lowest_shot: 0.0,
                hanging_wall: -0.5,
            },
        })
    }

    /// A ball of radius 10 at a place along X.
    fn ball(id: CarrierId, weight: f32, place: f32) -> CrowdBody {
        let volume = Volume {
            joint: None,
            centre: [place, 0.0, 0.0],
            shape: Shape::Sphere { radius: 10.0 },
        };
        CrowdBody {
            id,
            weight,
            support: None,
            volumes: vec![ConvexVolume::new(&volume, &Affine3A::IDENTITY, 1.0)],
        }
    }

    #[test]
    fn the_lighter_unit_moves_the_most() {
        let arena = arena();
        let crowd = Crowd {
            arena: &arena,
            immovable_weight: 1000.0,
        };
        assert_eq!(crowd.first_share(100.0, 300.0), 0.75);
        assert_eq!(crowd.first_share(100.0, 1000.0), 1.0);
        assert_eq!(crowd.first_share(5000.0, 10.0), 0.0);
        assert_eq!(crowd.first_share(2000.0, 2000.0), 0.5);
    }

    #[test]
    fn a_light_shot_goes_out_of_the_way_of_a_unit() {
        let arena = arena();
        let crowd = Crowd {
            arena: &arena,
            immovable_weight: 1000.0,
        };
        let [mut unit, mut shot] = [
            ball(CarrierId::Unit(UnitId(0)), 99.0, 0.0),
            ball(CarrierId::Shot(4), 1.0, 10.0),
        ];
        let [first, second] = crowd.part(&mut unit, &mut shot).expect("they touch");
        assert!(first.abs_diff_eq(Vec3::X * -0.1, 1e-2), "{first}");
        assert!(second.abs_diff_eq(Vec3::X * 9.9, 1e-2), "{second}");
        // What stands on it does not push it.
        let mut standing = CrowdBody {
            support: Some((CarrierId::Shot(4), 0)),
            ..ball(CarrierId::Unit(UnitId(0)), 99.0, 0.0)
        };
        let mut shot = ball(CarrierId::Shot(4), 1.0, 10.0);
        assert_eq!(crowd.part(&mut standing, &mut shot), None);
    }

    #[test]
    fn every_volume_that_still_touches_pushes_in_its_turn() {
        let arena = arena();
        let crowd = Crowd {
            arena: &arena,
            immovable_weight: 1000.0,
        };
        let mut unit = ball(CarrierId::Unit(UnitId(0)), 50.0, 8.0);
        unit.volumes.extend(ball(unit.id, unit.weight, 0.0).volumes);
        let mut other = ball(CarrierId::Unit(UnitId(1)), 50.0, 15.0);
        // The last volume pushes by 5, which leaves 8 to the first one.
        let [first, second] = crowd.part(&mut unit, &mut other).expect("they touch");
        assert!(first.abs_diff_eq(Vec3::X * -6.5, 1e-2), "{first}");
        assert!(second.abs_diff_eq(Vec3::X * 6.5, 1e-2), "{second}");
        // They only just touch then, unless a rounding keeps them apart.
        let [first, second] = crowd.part(&mut unit, &mut other).unwrap_or_default();
        assert!(first.length() + second.length() < 1e-3, "{first} {second}");
    }
}
