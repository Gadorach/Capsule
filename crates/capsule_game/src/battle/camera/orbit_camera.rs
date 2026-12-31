use capsule_content::definition::OrbitDefinition;
use capsule_content::definition::borg::EndView;
use capsule_simulation::angle::Heading;
use glam::Vec3;

use super::CameraLook;

/// A camera that turns around a unit once the battle is over.
#[derive(Debug, Clone, PartialEq)]
pub struct OrbitCamera {
    definition: OrbitDefinition,
    view: EndView,
    /// What multiplies the distance, the smallest views being farther.
    zoom: f32,
    /// Angle from the front of the unit to the last place of the camera, in degrees.
    side: f32,
    /// Angle to that last place, in degrees.
    turn: f32,
    distance: f32,
    /// What is added to the height of the camera.
    lift: f32,
    eye: Vec3,
    focus: Vec3,
}

/// How a unit is shown from all around.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OrbitOrder {
    /// How the camera moves.
    pub definition: OrbitDefinition,
    /// What the borg gives for it.
    pub view: EndView,
    /// What multiplies the distances.
    pub zoom: f32,
    /// Which of the two sides of the borg is shown.
    pub shows_second_side: bool,
}

impl OrbitCamera {
    /// A camera at its first place.
    pub fn new(order: OrbitOrder, position: Vec3, facing: Heading) -> Self {
        let OrbitOrder {
            definition,
            view,
            zoom,
            shows_second_side,
        } = order;
        let side = if definition.ends_on_side {
            view.sides[usize::from(shows_second_side)]
        } else {
            0.0
        };
        let mut camera = Self {
            definition,
            view,
            zoom,
            side,
            // The camera comes from the other side of the borg.
            turn: if side < 0.0 {
                definition.turn
            } else {
                -definition.turn
            },
            distance: view.start_distance,
            lift: view.height * definition.lift,
            eye: position,
            focus: position,
        };
        camera.place(position, facing);
        camera
    }

    /// Moves for one tick around a unit.
    pub fn advance(&mut self, position: Vec3, facing: Heading) {
        let definition = &self.definition;
        let end = self.view.end_distance * definition.distance;
        let step = match definition.distance_ticks {
            0 => 0.0,
            ticks => (end - self.view.start_distance) / ticks as f32,
        };
        self.distance = (self.distance + step).max(end);
        let limit = self.view.height * definition.lift_limit;
        self.lift = (self.lift * definition.lift_keep + definition.lift_speed).min(limit);
        self.turn = self.turn * definition.turn_keep + definition.turn_speed;
        self.place(position, facing);
    }

    /// Where the camera is.
    pub fn look(&self) -> CameraLook {
        CameraLook::new(self.eye, self.focus)
    }

    fn place(&mut self, position: Vec3, facing: Heading) {
        let way = facing.turned(self.side).turned(self.turn).vector();
        let rise = self.lift * self.zoom + self.view.height * self.definition.rise;
        self.focus = position + Vec3::Y * self.view.height * self.definition.height;
        self.eye = position + way * self.distance * self.zoom + Vec3::Y * rise;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEW: EndView = EndView {
        height: 100.0,
        start_distance: 400.0,
        end_distance: 300.0,
        sides: [-30.0, 30.0],
    };
    const WINNER: OrbitDefinition = OrbitDefinition {
        height: 0.8,
        rise: 0.5,
        lift: 1.0,
        lift_keep: 0.92,
        lift_speed: 0.0,
        lift_limit: 1.0,
        distance: 0.5,
        distance_ticks: 60,
        ends_on_side: true,
        turn: 168.75,
        turn_keep: 0.92,
        turn_speed: 0.0,
    };

    #[test]
    fn the_camera_comes_from_behind_to_one_side_of_the_front() {
        let order = OrbitOrder {
            definition: WINNER,
            view: VIEW,
            zoom: 1.0,
            shows_second_side: true,
        };
        let mut camera = OrbitCamera::new(order, Vec3::ZERO, Heading::default());
        assert!(camera.eye.z < 0.0, "{camera:?}");
        for _ in 0..200 {
            camera.advance(Vec3::ZERO, Heading::default());
        }
        let end = Heading::from_degrees(30.0).vector() * 150.0 + Vec3::Y * 50.0;
        assert!(camera.eye.abs_diff_eq(end, 0.1), "{camera:?}");
        assert_eq!(camera.focus, Vec3::Y * 80.0);
    }
}
