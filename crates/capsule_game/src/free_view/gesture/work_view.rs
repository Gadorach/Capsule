use capsule_modelling::transform::GestureView;
use capsule_modelling::view::{OrbitCamera, ViewSpace};
use egui::{Pos2, Ui};
use glam::{Vec2, Vec3};

/// Steps of a move for each square of the floor.
const STEPS_PER_SQUARE: f32 = 10.0;

/// Where what the player works on is on the screen, and where the mouse is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WorkView {
    /// Where the places are.
    pub space: ViewSpace,
    /// The camera.
    pub camera: OrbitCamera,
    /// The mouse, in points.
    pub mouse: Pos2,
}

impl WorkView {
    /// The view as the mouse is now, or where it was last.
    pub fn new(ui: &Ui, space: ViewSpace, camera: OrbitCamera) -> Self {
        let mouse = ui.input(|input| input.pointer.latest_pos());
        Self {
            space,
            camera,
            mouse: mouse.unwrap_or_else(|| ui.max_rect().center()),
        }
    }

    /// Where the mouse is, in points.
    pub fn position(&self) -> Vec2 {
        Vec2::new(self.mouse.x, self.mouse.y)
    }

    /// The way the camera looks.
    pub fn forward(&self) -> Vec3 {
        self.camera.rotation() * Vec3::NEG_Z
    }

    /// The view as a gesture follows it.
    pub fn gesture(&self, snaps: bool) -> GestureView {
        GestureView {
            space: self.space,
            forward: self.forward(),
            mouse: self.position(),
            snaps,
            step: gesture_step(self.camera.place().height),
        }
    }
}

/// Length of a step of a move in a view that shows some height.
pub fn gesture_step(height: f32) -> f32 {
    OrbitCamera::square_for(height) / STEPS_PER_SQUARE
}
