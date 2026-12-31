use glam::Vec3;

use super::KeptBody;
use crate::arena::{StageContact, Surface};

/// How many bodies that stand one on the other a push goes up through.
const PASSENGER_LEVELS: usize = 2;

/// What the stage does to all the units in a tick, by the number of the unit.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct KeptBodies(pub(super) Vec<KeptBody>);

impl KeptBodies {
    /// Pushes a unit as something of the stage pushes a part of it.
    ///
    /// What stands on it goes along, and a ceiling also presses what it stands on.
    pub(super) fn take(&mut self, unit: usize, contact: &StageContact) {
        let body = &mut self.0[unit];
        body.wall_pushes += contact.wall_pushes;
        body.press = body.press.max(contact.press);
        let crossed = contact.way_back.map(|(surface, _)| surface);
        body.touches_wall |= contact.wall_pushes > 0 || crossed == Some(Surface::Wall);
        body.touches_ceiling |= contact.ceilings.is_some() || crossed == Some(Surface::Ceiling);
        let is_pressed = body.touches_ceiling;
        self.push(unit, contact.movement());
        if is_pressed {
            self.press_carriers(unit, contact.movement() - contact.walls);
        }
    }

    /// Pushes a unit as much as something has pushed the one it is pulled to, unless something has pushed it too.
    pub(super) fn push_together(&mut self, pair: [usize; 2]) {
        let pushes = pair.map(|unit| self.0[unit].crowding + self.0[unit].movement);
        let (free, push) = match pushes.map(|push| push == Vec3::ZERO) {
            [true, false] => (pair[0], pushes[1]),
            [false, true] => (pair[1], pushes[0]),
            _ => return,
        };
        if !self.0[free].is_immovable {
            self.push(free, push);
        }
    }

    /// Moves a unit and what stands on it.
    fn push(&mut self, unit: usize, movement: Vec3) {
        if movement == Vec3::ZERO {
            return;
        }
        let mut moved = vec![unit];
        for _ in 0..PASSENGER_LEVELS {
            let passengers = self.standing_on(&moved);
            moved.extend(passengers);
        }
        for unit in moved {
            self.0[unit].movement += movement;
        }
    }

    /// Moves everything a unit stands on, one under the other.
    fn press_carriers(&mut self, unit: usize, movement: Vec3) {
        if movement == Vec3::ZERO {
            return;
        }
        let mut carrier = self.0[unit].carrier;
        for _ in 0..self.0.len() {
            let Some(unit) = carrier else { return };
            self.0[unit].movement += movement;
            carrier = self.0[unit].carrier;
        }
    }

    /// The units that stand on some others and are not among them.
    fn standing_on(&self, carriers: &[usize]) -> Vec<usize> {
        let bodies = self.0.iter().enumerate();
        let others = bodies.filter(|(unit, _)| !carriers.contains(unit));
        let is_on = |body: &KeptBody| body.carrier.is_some_and(|carrier| carriers.contains(&carrier));
        others
            .filter_map(|(unit, body)| is_on(body).then_some(unit))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Four units that stand one on the other, the last one at the bottom, and one that stands alone.
    fn pile() -> KeptBodies {
        let carriers = [Some(1), Some(2), Some(3), None, None];
        let body = |carrier| KeptBody {
            carrier,
            ..KeptBody::default()
        };
        KeptBodies(carriers.map(body).into())
    }

    fn heights(bodies: &KeptBodies) -> Vec<f32> {
        bodies.0.iter().map(|body| body.movement.y).collect()
    }

    #[test]
    fn a_wall_pushes_a_unit_with_what_stands_on_it() {
        let mut bodies = pile();
        let contact = StageContact {
            walls: Vec3::Y,
            wall_pushes: 1,
            ..StageContact::default()
        };
        bodies.take(3, &contact);
        assert_eq!(heights(&bodies), [0.0, 1.0, 1.0, 1.0, 0.0]);
        assert!(bodies.0[3].touches_wall && !bodies.0[2].touches_wall);
        bodies.take(0, &contact);
        assert_eq!(heights(&bodies), [1.0, 1.0, 1.0, 1.0, 0.0]);
    }

    #[test]
    fn a_unit_follows_the_push_of_the_one_it_is_pulled_to() {
        let mut bodies = pile();
        bodies.0[4].crowding = Vec3::Y * 3.0;
        bodies.push_together([1, 4]);
        assert_eq!(heights(&bodies), [3.0, 3.0, 0.0, 0.0, 0.0]);
        // Both have been pushed now.
        bodies.push_together([1, 4]);
        assert_eq!(heights(&bodies), [3.0, 3.0, 0.0, 0.0, 0.0]);
        bodies.0[2].is_immovable = true;
        bodies.push_together([4, 2]);
        assert_eq!(heights(&bodies), [3.0, 3.0, 0.0, 0.0, 0.0]);
    }

    #[test]
    fn a_ceiling_presses_what_a_unit_stands_on() {
        let mut bodies = pile();
        let contact = StageContact {
            ceilings: Some(Vec3::Y * -2.0),
            press: 2.0,
            way_back: Some((Surface::Wall, Vec3::Y * -1.0)),
            ..StageContact::default()
        };
        bodies.take(0, &contact);
        assert_eq!(heights(&bodies), [-3.0, -3.0, -3.0, -3.0, 0.0]);
        let body = &bodies.0[0];
        assert!(body.touches_ceiling && body.touches_wall && body.press == 2.0);
    }
}
