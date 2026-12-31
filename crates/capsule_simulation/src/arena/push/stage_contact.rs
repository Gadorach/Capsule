use glam::Vec3;

use super::{PushedSphere, StageSphere};
use crate::arena::{Arena, Surface};

/// What the walls and the ceilings do to a part of a body.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct StageContact {
    /// Movement the walls give it.
    pub(crate) walls: Vec3,
    /// Number of times a wall has pushed it.
    pub(crate) wall_pushes: u32,
    /// Movement the ceilings give it, if it touches any.
    pub(crate) ceilings: Option<Vec3>,
    /// How far down the push of a ceiling that goes the furthest down has gone.
    pub(crate) press: f32,
    /// What brings it back in front of the wall or the ceiling it has gone through, if it has.
    pub(crate) way_back: Option<(Surface, Vec3)>,
}

impl StageContact {
    /// Pushes a sphere out of the walls and the ceilings of an arena, one piece after another.
    ///
    /// The walls only stop what was in front of them a tick ago.
    pub(crate) fn new(arena: &Arena, sphere: &StageSphere) -> Self {
        let mut contact = Self::default();
        if !arena.is_inside(sphere.centre) {
            return contact;
        }
        let StageSphere { last, radius, .. } = *sphere;
        let mut pushed = PushedSphere {
            centre: sphere.centre,
            radius,
        };
        for wall in pushed.pieces(&arena.surfaces.walls) {
            if wall.distance(last) >= 0.0 {
                pushed.leave(wall, |movement| {
                    contact.walls += movement;
                    contact.wall_pushes += 1;
                });
            }
        }
        for ceiling in pushed.pieces(&arena.surfaces.ceiling) {
            pushed.leave(ceiling, |movement| {
                *contact.ceilings.get_or_insert_default() += movement;
                contact.press = contact.press.max(-movement.y);
            });
        }
        contact.bring_back(arena, last, &pushed);
        contact
    }

    /// How far it goes in all.
    pub(crate) fn movement(&self) -> Vec3 {
        let way_back = self.way_back.map(|(_, movement)| movement);
        self.walls + self.ceilings.unwrap_or_default() + way_back.unwrap_or_default()
    }

    /// Brings a sphere back in front of the wall or the ceiling that is between its last place and the new one.
    fn bring_back(&mut self, arena: &Arena, last: Vec3, sphere: &PushedSphere) {
        let PushedSphere { centre, radius } = *sphere;
        if !arena.is_inside(centre) || !arena.is_inside(last) {
            return;
        }
        let crossing = arena.crossing(last, centre);
        let Some(crossing) = crossing.filter(|crossing| crossing.surface != Surface::Floor) else {
            return;
        };
        let movement = crossing.place + crossing.normal * radius - centre;
        if crossing.normal.dot(movement) < 0.0 {
            return;
        }
        self.way_back = Some((crossing.surface, movement));
        if crossing.surface == Surface::Ceiling {
            self.press = self.press.max(-movement.y);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arena::test_arena::room;

    const RADIUS: f32 = 10.0;

    fn contact(last: Vec3, centre: Vec3) -> StageContact {
        let sphere = StageSphere {
            last,
            centre,
            radius: RADIUS,
        };
        StageContact::new(&room(), &sphere)
    }

    #[test]
    fn a_wall_pushes_what_was_in_front_of_it() {
        let (front, end) = (Vec3::new(20.0, 50.0, 0.0), Vec3::new(3.0, 50.0, 4.0));
        let pushed = contact(front, end);
        assert_eq!(end + pushed.walls, Vec3::new(10.0, 50.0, 4.0));
        assert!(pushed.wall_pushes > 0 && pushed.ceilings.is_none() && pushed.way_back.is_none());
        // What comes from behind it goes on.
        let behind = contact(Vec3::new(-5.0, 50.0, 0.0), Vec3::new(3.0, 50.0, 0.0));
        assert_eq!((behind.walls, behind.wall_pushes), (Vec3::ZERO, 0));
    }

    #[test]
    fn what_goes_through_a_wall_is_brought_back() {
        let (front, behind) = (Vec3::new(20.0, 50.0, 0.0), Vec3::new(-20.0, 50.0, 0.0));
        let way_back = contact(front, behind).way_back;
        assert_eq!(way_back, Some((Surface::Wall, Vec3::X * 30.0)));
        // It leaves it from behind as it wants.
        assert_eq!(contact(behind, front + Vec3::X * 20.0).way_back, None);
    }

    #[test]
    fn a_ceiling_pushes_down() {
        let place = Vec3::new(200.0, 145.0, 0.0);
        let pushed = contact(place, place);
        assert_eq!((pushed.ceilings, pushed.press), (Some(Vec3::Y * -5.0), 5.0));
        let through = contact(Vec3::new(200.0, 100.0, 0.0), Vec3::new(200.0, 180.0, 0.0));
        assert_eq!(through.way_back, Some((Surface::Ceiling, Vec3::Y * -40.0)));
        assert_eq!((through.press, through.movement()), (40.0, Vec3::Y * -40.0));
    }

    #[test]
    fn a_floor_pushes_nothing() {
        let through = contact(Vec3::new(200.0, 20.0, 0.0), Vec3::new(200.0, -20.0, 0.0));
        assert_eq!(through, StageContact::default());
    }

    #[test]
    fn nothing_happens_out_of_the_stage() {
        let outside = contact(Vec3::new(20.0, 50.0, 0.0), Vec3::new(-600.0, 50.0, 0.0));
        assert_eq!(outside, StageContact::default());
    }
}
