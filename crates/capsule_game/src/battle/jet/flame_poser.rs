use capsule_content::definition::jet::{JetDefinition, JetFlame};
use capsule_simulation::battle::{BattleUnit, flame_place};
use glam::{Affine3A, Quat, Vec3};

use super::PosedFlame;

/// Least movement in a tick that turns the flames.
const LEAST_MOVEMENT: f32 = 0.01;

/// Places the flames of the jets a unit has lit.
#[derive(Debug, Clone, Copy)]
pub struct FlamePoser<'a> {
    /// The unit.
    pub unit: &'a BattleUnit,
    /// Its flames a tick before.
    pub before: &'a [PosedFlame],
    /// Its movement in the last tick.
    pub movement: Vec3,
    /// Ticks since the start of the battle.
    pub tick: usize,
}

impl FlamePoser<'_> {
    /// The flames of the unit.
    pub fn flames(&self) -> Vec<PosedFlame> {
        let lit = &self.unit.state().body.jets;
        let jets = self.unit.profile().borg.jets.iter().enumerate();
        jets.filter(|(_, jet)| lit.contains(&jet.number))
            .flat_map(|(position, jet)| {
                let flames = jet.flames.iter().enumerate();
                flames.map(move |(index, flame)| self.flame(jet, flame, (position, index)))
            })
            .collect()
    }

    fn flame(&self, jet: &JetDefinition, flame: &JetFlame, place: (usize, usize)) -> PosedFlame {
        let part = flame.part.as_deref();
        let pose = self.unit.pose();
        let part = part.and_then(|name| pose.placed_part(&self.unit.profile().borg, name));
        let base = part.unwrap_or_else(|| pose.joint(flame.joint)) * flame_place(flame);
        let own = base.transform_vector3(Vec3::Y).normalize_or(Vec3::Y);
        let mut direction = own;
        if flame.bend > 0.0 {
            if self.movement.length() >= LEAST_MOVEMENT {
                direction = turned(direction, self.movement, flame.bend);
            }
            if let Some(before) = self.before.iter().find(|before| before.place == place) {
                direction = turned(before.direction, direction, jet.turn_rate);
            }
        }
        let size = Vec3::from(jet.flicker.size(self.tick, place.1)) * flame.size;
        let turn = Affine3A::from_quat(Quat::from_rotation_arc(own, direction));
        let mut placement = turn * base * Affine3A::from_scale(size);
        placement.translation = base.translation;
        PosedFlame {
            place,
            picture: flame.picture.clone(),
            direction,
            placement,
        }
    }
}

/// A direction turned towards another one by an angle at most, in degrees.
fn turned(from: Vec3, to: Vec3, greatest: f32) -> Vec3 {
    let to = to.normalize_or(from);
    let angle = from.angle_between(to);
    let turn = Quat::from_rotation_arc(from, to);
    let share = (greatest.to_radians() / angle.max(f32::EPSILON)).min(1.0);
    (Quat::IDENTITY.slerp(turn, share) * from).normalize_or(from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_direction_turns_no_further_than_asked() {
        let turned_little = turned(Vec3::Y, Vec3::X * 3.0, 30.0);
        assert!((turned_little.angle_between(Vec3::Y).to_degrees() - 30.0).abs() < 0.01);
        assert!(turned(Vec3::Y, Vec3::new(0.1, 1.0, 0.0), 30.0).x > 0.09);
        assert_eq!(turned(Vec3::Y, Vec3::Y, 30.0), Vec3::Y);
    }
}
