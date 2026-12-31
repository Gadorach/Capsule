use capsule_content::definition::EndDefinition;
use capsule_simulation::angle::Heading;
use capsule_simulation::arena::Arena;
use glam::{Vec2, Vec3};

use super::CameraLook;

/// Horizontal distance under which a direction means nothing.
const SHORTEST_DISTANCE: f32 = 0.001;
/// Turn from the way of the blow to the camera, in degrees.
const SIDE_TURN: f32 = 90.0;

/// The camera that shows the last blow of a battle from its side, then the one who has struck it.
#[derive(Debug, Clone, PartialEq)]
pub struct BlowCamera {
    definition: EndDefinition,
    phase: BlowPhase,
    eye: Vec3,
    focus: Vec3,
}

/// A unit the camera shows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShownUnit {
    /// Where the feet of the unit are.
    pub position: Vec3,
    /// Direction the unit looks at.
    pub facing: Heading,
    /// Height of its body.
    pub height: f32,
    /// Height its usual camera looks at.
    pub focus_height: f32,
    /// Nearest its usual camera comes.
    pub nearest: f32,
}

/// What the camera does, in order.
#[derive(Debug, Clone, Copy, PartialEq)]
enum BlowPhase {
    /// It turns to the victim.
    Victim,
    /// It goes to the striker, for some more ticks.
    Going {
        /// Place it goes to.
        end: Vec3,
        /// Ticks left.
        ticks: u32,
    },
    /// It stays near the striker.
    Striker,
}

impl BlowCamera {
    /// A camera on the side of the way from the striker to the victim.
    pub fn new(definition: EndDefinition, victim: &ShownUnit, striker: &ShownUnit) -> Self {
        let way = striker.position - victim.position;
        let way = Vec2::new(way.x, way.z);
        let heading = if way.length() > SHORTEST_DISTANCE {
            Heading::of(way)
        } else {
            victim.facing
        };
        let focus = victim.position + Vec3::Y * victim.focus_height * definition.blow_height;
        let side = heading.turned(SIDE_TURN).vector();
        Self {
            phase: BlowPhase::Victim,
            eye: focus + side * victim.height * definition.blow_distance,
            focus,
            definition,
        }
    }

    /// Leaves the victim for the striker, unless it has already.
    pub fn leave_victim(&mut self, striker: &ShownUnit) {
        if self.phase != BlowPhase::Victim {
            return;
        }
        let place = self.striker_focus(striker);
        let way = self.focus - place;
        let end = if way.length() < striker.nearest {
            place + way.normalize_or_zero() * striker.nearest
        } else {
            self.focus
        };
        self.phase = BlowPhase::Going {
            end,
            ticks: self.definition.striker_ticks,
        };
    }

    /// Moves for one tick.
    pub fn advance(&mut self, victim: &ShownUnit, striker: &ShownUnit, arena: &Arena) {
        match self.phase {
            BlowPhase::Victim => {
                let height = victim.focus_height * self.definition.blow_height;
                let place = victim.position + Vec3::Y * height;
                self.focus = self.focus.lerp(place, self.definition.blow_follow);
                return;
            }
            BlowPhase::Going { end, ticks } => {
                let share = (ticks.max(1) as f32).recip();
                self.eye = self.eye.lerp(end, share);
                self.focus = self.focus.lerp(self.striker_focus(striker), share);
                self.phase = match ticks {
                    0 | 1 => BlowPhase::Striker,
                    _ => BlowPhase::Going {
                        end,
                        ticks: ticks - 1,
                    },
                };
            }
            BlowPhase::Striker => {
                self.focus = self.striker_focus(striker);
                let way = (self.eye - self.focus).normalize_or_zero();
                let place = self.focus + way * striker.nearest;
                self.eye = self.eye.lerp(place, self.definition.striker_follow);
            }
        }
        let floor = arena.floor_at(self.eye.x, self.eye.z, self.eye.y + striker.height);
        self.eye.y = self.eye.y.max(floor.height + self.definition.floor_margin);
    }

    /// Where the camera is.
    pub fn look(&self) -> CameraLook {
        CameraLook::new(self.eye, self.focus)
    }

    fn striker_focus(&self, striker: &ShownUnit) -> Vec3 {
        striker.position + Vec3::Y * striker.focus_height * self.definition.striker_height
    }
}

#[cfg(test)]
mod tests {
    use capsule_content::definition::StageBounds;
    use capsule_model::collision::CollisionMesh;
    use capsule_simulation::arena::{ArenaMargins, ArenaSurfaces};

    use super::*;

    fn definition() -> EndDefinition {
        EndDefinition {
            blow_distance: 3.0,
            blow_height: 0.5,
            blow_follow: 0.2,
            striker_ticks: 40,
            striker_height: 0.7,
            striker_follow: 0.2,
            floor_margin: 20.0,
            ..EndDefinition::default()
        }
    }

    fn unit(position: Vec3) -> ShownUnit {
        ShownUnit {
            position,
            facing: Heading::default(),
            height: 100.0,
            focus_height: 60.0,
            nearest: 200.0,
        }
    }

    fn arena() -> Arena {
        Arena::new(ArenaSurfaces {
            floor: CollisionMesh::default(),
            walls: CollisionMesh::default(),
            ceiling: CollisionMesh::default(),
            bounds: StageBounds {
                minimum: [-10_000.0; 3],
                maximum: [10_000.0; 3],
            },
            margins: ArenaMargins {
                units: 0.0,
                shots: 0.0,
                lowest_shot: -10_000.0,
                hanging_wall: -0.5,
            },
        })
    }

    #[test]
    fn the_blow_is_seen_from_its_side() {
        let (victim, striker) = (unit(Vec3::ZERO), unit(Vec3::Z * 500.0));
        let camera = BlowCamera::new(definition(), &victim, &striker);
        assert!(
            camera.eye.abs_diff_eq(Vec3::new(300.0, 30.0, 0.0), 0.01),
            "{camera:?}"
        );
        let alone = BlowCamera::new(definition(), &victim, &victim);
        assert!(alone.eye.abs_diff_eq(camera.eye, 0.01), "{alone:?}");
    }

    #[test]
    fn the_camera_ends_near_the_striker() {
        let (victim, striker) = (unit(Vec3::ZERO), unit(Vec3::Z * 500.0));
        let mut camera = BlowCamera::new(definition(), &victim, &striker);
        camera.leave_victim(&striker);
        for _ in 0..40 {
            camera.advance(&victim, &striker, &arena());
        }
        assert_eq!(camera.phase, BlowPhase::Striker);
        assert!(
            camera.eye.abs_diff_eq(Vec3::new(0.0, 30.0, 0.0), 0.1),
            "{camera:?}"
        );
        for _ in 0..80 {
            camera.advance(&victim, &striker, &arena());
        }
        let distance = camera.eye.distance(camera.focus);
        assert!((distance - striker.nearest).abs() < 1.0, "{camera:?}");
    }
}
