use egui::{Pos2, Rect, Vec2};

use super::Brush;
use crate::launcher::look::LookColour;

/// Room under the line around a panel, for its shade.
const SHADE: f32 = 1.0;
/// Radius of what is inside the line of a screw, as a share of its own.
const SCREW_INSIDE: f32 = 0.85;
/// Size of the cross of a screw, as a share of its radius.
const SCREW_CROSS: f32 = 0.52;

/// Draws a panel with a line around it and a screw in each corner.
pub fn draw_panel(brush: Brush, area: Rect) {
    let panel = brush.look.window.panel;
    let colours = brush.look.window.colours;
    let around = panel.round + panel.edge;
    let shade = area
        .expand(panel.edge + SHADE)
        .translate(Vec2::new(0.0, panel.edge));
    brush.fill(shade, around, colours.rule);
    brush.fill(area.expand(panel.edge), around, colours.edge);
    brush.fill(area, panel.round, colours.panel);
    let corners = area.shrink(panel.screw);
    for (place, turn) in [
        (corners.left_top(), -panel.leaning),
        (corners.right_top(), panel.leaning),
        (corners.left_bottom(), panel.leaning),
        (corners.right_bottom(), -panel.leaning),
    ] {
        draw_screw(brush, place, panel.screw, turn, colours.steel);
    }
}

/// Draws a screw whose cross is turned by some degrees.
pub fn draw_screw(brush: Brush, place: Pos2, radius: f32, turn: f32, colour: LookColour) {
    let ink = brush.look.window.colours.ink;
    let round = |radius: f32| Rect::from_center_size(place, Vec2::splat(radius + radius));
    brush.fill_round(round(radius), ink);
    brush.fill_round(round(radius * SCREW_INSIDE), colour);
    brush.shape(&brush.look.cross, place, radius * SCREW_CROSS, turn, ink);
}
