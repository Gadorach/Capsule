use capsule_modelling::view::{OrbitCamera, ViewSide};
use capsule_render::overlay::OverlayColour;
use egui::{Align2, Color32, FontId, Id, Rect, Sense, Stroke, Ui, Vec2, vec2};
use glam::Vec3;

use crate::free_view::AXIS_COLOURS;

/// Length of its arms.
const ARM: f32 = 30.0;
/// Radius of the balls at the end of the arms.
const BALL: f32 = 9.0;
/// Space between it and the corner of the view.
const MARGIN: f32 = 14.0;
const ARM_WIDTH: f32 = 2.0;
const LETTER_SIZE: f32 = 12.0;
/// What the colour of an axis is multiplied by at the end that goes the other way.
const DIM: f32 = 0.45;
const LETTERS: [&str; 3] = ["X", "Y", "Z"];
/// The axes, with the sides their two ends are seen from.
const ENDS: [(usize, f32, ViewSide); 6] = [
    (0, 1.0, ViewSide::Right),
    (0, -1.0, ViewSide::Left),
    (1, 1.0, ViewSide::Top),
    (1, -1.0, ViewSide::Bottom),
    (2, 1.0, ViewSide::Front),
    (2, -1.0, ViewSide::Back),
];

/// Draws the axes as the camera sees them in a corner of the view, and looks from the side the player clicks.
pub fn show_compass(ui: &mut Ui, view: Rect, camera: &mut OrbitCamera) {
    let reach = ARM + BALL;
    let centre = view.right_top() + vec2(-MARGIN - reach, MARGIN + reach);
    let to_screen = camera.rotation().inverse();
    let mut ends = ENDS.map(|(axis, way, side)| {
        let mut direction = Vec3::ZERO;
        direction[axis] = way;
        (to_screen * direction, axis, way, side)
    });
    ends.sort_by(|(first, ..), (second, ..)| first.z.total_cmp(&second.z));
    let mut asked = None;
    for (seen, axis, way, side) in ends {
        let end = centre + vec2(seen.x, -seen.y) * ARM;
        let ball = Rect::from_center_size(end, Vec2::splat(BALL * 2.0));
        let response = ui.interact(
            ball,
            Id::unique("compass").with((axis, way > 0.0)),
            Sense::click(),
        );
        let OverlayColour([red, green, blue, _]) = AXIS_COLOURS[axis];
        let colour = Color32::from_rgb(red, green, blue);
        let painter = ui.painter();
        if way > 0.0 {
            painter.line_segment([centre, end], Stroke::new(ARM_WIDTH, colour));
            painter.circle_filled(end, BALL, colour);
            let font = FontId::proportional(LETTER_SIZE);
            painter.text(end, Align2::CENTER_CENTER, LETTERS[axis], font, Color32::BLACK);
        } else {
            painter.circle(
                end,
                BALL * 0.8,
                colour.gamma_multiply(DIM),
                Stroke::new(1.0, colour),
            );
        }
        if response.hovered() {
            painter.circle_stroke(end, BALL, Stroke::new(ARM_WIDTH, Color32::WHITE));
        }
        if response.clicked() {
            asked = Some(side);
        }
    }
    if let Some(side) = asked {
        let is_there = camera.side() == Some(side);
        camera.look_from(if is_there { side.opposite() } else { side });
    }
}
