use std::f32::consts::{PI, TAU};

use egui::{Button, Color32, Painter, Pos2, Rect, Response, Shape, Stroke, StrokeKind, Ui, Vec2, vec2};

/// Width of the button of an icon.
pub const BUTTON_WIDTH: f32 = 26.0;
/// Half the size of an icon.
const REACH: f32 = 6.5;
const LINE_WIDTH: f32 = 1.6;
/// Points of a line that bends.
const BEND_STEPS: u8 = 16;

/// A sign of the editor, painted in the colour of the texts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    /// Choose a file, or another model.
    Open,
    /// Go back to what was there.
    Undo,
    /// Do again what has been undone.
    Redo,
    /// The corners of the faces.
    Vertices,
    /// The sides of the faces.
    Edges,
    /// The faces.
    Faces,
    /// Things stick to the others as they move.
    Snap,
    /// What is behind is chosen too.
    SeeThrough,
    /// What is around moves too.
    Proportional,
    /// A joint moves without those it carries.
    Alone,
    /// Go to the first frame.
    First,
    /// Go on.
    Play,
    /// Stop there.
    Pause,
    /// Stop, and forget where it was.
    Stop,
    /// Go to the last frame.
    Last,
    /// Start again at the end.
    Repeat,
    /// It is seen.
    Seen,
    /// It is not seen.
    Hidden,
    /// It is heard.
    Heard,
    /// It is not heard.
    Silent,
    /// Things move.
    Move,
    /// Things turn.
    Turn,
    /// Things change size.
    Resize,
}

impl Icon {
    /// Adds a button that shows it.
    pub fn button(self, ui: &mut Ui) -> Response {
        self.add(ui, Button::new(""))
    }

    /// Adds a button that shows it, and that can stay down.
    pub fn choice(self, ui: &mut Ui, is_on: bool) -> Response {
        self.add(ui, Button::selectable(is_on, ""))
    }

    /// Adds a button that only shows it.
    pub fn bare(self, ui: &mut Ui) -> Response {
        self.add(ui, Button::new("").frame(false))
    }

    fn add(self, ui: &mut Ui, button: Button) -> Response {
        let size = vec2(BUTTON_WIDTH, ui.spacing().interact_size.y);
        let response = ui.add(button.min_size(size));
        let colour = ui.style().interact(&response).fg_stroke.color;
        self.paint(ui.painter(), response.rect.center(), colour);
        response
    }

    /// Paints it around a point.
    pub fn paint(self, painter: &Painter, centre: Pos2, colour: Color32) {
        let stroke = Stroke::new(LINE_WIDTH, colour);
        let at = |x: f32, y: f32| centre + vec2(x, y) * REACH;
        let line = |points: Vec<Pos2>| {
            painter.add(Shape::line(points, stroke));
        };
        let filled = |points: Vec<Pos2>| {
            painter.add(Shape::convex_polygon(points, colour, Stroke::NONE));
        };
        // An arc around a point, whose angles go from the right to the bottom.
        let arc = |middle: Vec2, reach: Vec2, angles: [f32; 2]| -> Vec<Pos2> {
            let steps = (0..=BEND_STEPS).map(|step| f32::from(step) / f32::from(BEND_STEPS));
            let angles = steps.map(|share| egui::lerp(angles[0]..=angles[1], share));
            let points = angles.map(|angle| middle + reach * Vec2::angled(angle));
            points.map(|point| at(point.x, point.y)).collect()
        };
        match self {
            Self::Open => {
                line(vec![
                    at(-1.0, 0.8),
                    at(-1.0, -0.7),
                    at(-0.3, -0.7),
                    at(0.0, -0.4),
                    at(0.8, -0.4),
                    at(0.8, -0.05),
                ]);
                line(vec![
                    at(-1.0, 0.8),
                    at(-0.6, -0.05),
                    at(1.15, -0.05),
                    at(0.8, 0.8),
                    at(-1.0, 0.8),
                ]);
            }
            Self::Undo | Self::Redo => {
                let side = if self == Self::Undo { 1.0 } else { -1.0 };
                let mut points = vec![at(-0.9 * side, -0.3), at(0.4 * side, -0.3)];
                let bend = arc(vec2(0.4, 0.2), vec2(0.5, 0.5), [-PI / 2.0, PI / 2.0]).into_iter();
                points.extend(bend.map(|point| centre + (point - centre) * vec2(side, 1.0)));
                points.push(at(-0.3 * side, 0.7));
                line(points);
                line(vec![
                    at(-0.4 * side, -0.8),
                    at(-0.9 * side, -0.3),
                    at(-0.4 * side, 0.2),
                ]);
            }
            Self::Vertices | Self::Edges | Self::Faces => {
                let square = Rect::from_center_size(centre, Vec2::splat(REACH * 1.5));
                if self == Self::Faces {
                    painter.rect_filled(square, 0.0, colour);
                    return;
                }
                let faint = Stroke::new(1.0, colour.gamma_multiply(0.5));
                painter.rect_stroke(square, 0.0, faint, StrokeKind::Middle);
                if self == Self::Edges {
                    painter.line_segment(
                        [square.right_top(), square.right_bottom()],
                        Stroke::new(LINE_WIDTH * 2.0, colour),
                    );
                } else {
                    painter.circle_filled(square.right_top(), LINE_WIDTH * 2.0, colour);
                }
            }
            Self::Snap => {
                let mut points = vec![at(-0.75, -0.9)];
                points.extend(arc(vec2(0.0, 0.1), Vec2::splat(0.75), [PI, 0.0]));
                points.push(at(0.75, -0.9));
                line(points);
                for left in [-1.05, 0.45] {
                    line(vec![at(left, -0.4), at(left + 0.6, -0.4)]);
                }
            }
            Self::SeeThrough => {
                let square = |from: f32, to: f32| Rect::from_two_pos(at(from, from), at(to, to));
                let faint = Stroke::new(1.0, colour.gamma_multiply(0.6));
                painter.rect_stroke(square(-0.95, 0.35), 0.0, faint, StrokeKind::Middle);
                painter.rect_stroke(square(-0.35, 0.95), 0.0, stroke, StrokeKind::Middle);
            }
            Self::Proportional => {
                painter.circle_stroke(centre, REACH, Stroke::new(1.0, colour));
                painter.circle_filled(centre, REACH * 0.4, colour);
            }
            Self::Alone => {
                line(vec![at(-0.45, 0.45), at(0.45, -0.45)]);
                painter.circle_filled(at(-0.6, 0.6), REACH * 0.4, colour);
                painter.circle_stroke(at(0.65, -0.65), REACH * 0.3, Stroke::new(1.0, colour));
            }
            Self::Play => filled(vec![at(-0.6, -0.9), at(0.9, 0.0), at(-0.6, 0.9)]),
            Self::Pause => {
                for left in [-0.7, 0.2] {
                    painter.rect_filled(
                        Rect::from_two_pos(at(left, -0.8), at(left + 0.5, 0.8)),
                        0.0,
                        colour,
                    );
                }
            }
            Self::Stop => {
                painter.rect_filled(
                    Rect::from_center_size(centre, Vec2::splat(REACH * 1.4)),
                    0.0,
                    colour,
                );
            }
            Self::First | Self::Last => {
                let side = if self == Self::First { 1.0 } else { -1.0 };
                filled(vec![
                    at(0.8 * side, -0.8),
                    at(-0.4 * side, 0.0),
                    at(0.8 * side, 0.8),
                ]);
                line(vec![at(-0.7 * side, -0.8), at(-0.7 * side, 0.8)]);
            }
            Self::Repeat => {
                line(arc(Vec2::ZERO, Vec2::splat(0.85), [-PI / 3.0, TAU * 0.7]));
                filled(vec![at(0.05, -1.25), at(0.75, -0.75), at(0.0, -0.3)]);
            }
            Self::Seen => {
                for angles in [[PI * 1.15, PI * 1.85], [PI * 0.15, PI * 0.85]] {
                    let below = if angles[0] < PI { -0.45 } else { 0.45 };
                    line(arc(vec2(0.0, below), vec2(1.12, 1.0), angles));
                }
                painter.circle_filled(centre, REACH * 0.33, colour);
            }
            Self::Heard | Self::Silent => {
                filled(vec![
                    at(-1.1, -0.35),
                    at(-0.5, -0.35),
                    at(-0.5, 0.35),
                    at(-1.1, 0.35),
                ]);
                filled(vec![at(-0.6, -0.3), at(0.05, -0.9), at(0.05, 0.9), at(-0.6, 0.3)]);
                if self == Self::Heard {
                    for reach in [0.45, 0.95] {
                        let bend = [-PI * 0.3, PI * 0.3];
                        line(arc(vec2(0.15, 0.0), Vec2::splat(reach), bend));
                    }
                } else {
                    line(vec![at(0.45, -0.4), at(1.15, 0.4)]);
                    line(vec![at(0.45, 0.4), at(1.15, -0.4)]);
                }
            }
            Self::Move => {
                line(vec![at(-1.0, 0.0), at(1.0, 0.0)]);
                line(vec![at(0.0, -1.0), at(0.0, 1.0)]);
                for way in [-1.0, 1.0] {
                    line(vec![at(0.6 * way, -0.4), at(way, 0.0), at(0.6 * way, 0.4)]);
                    line(vec![at(-0.4, 0.6 * way), at(0.0, way), at(0.4, 0.6 * way)]);
                }
            }
            Self::Turn => {
                line(arc(Vec2::ZERO, Vec2::splat(0.9), [PI * 0.1, PI * 1.5]));
                filled(vec![at(-0.1, -1.4), at(0.65, -0.9), at(-0.1, -0.4)]);
            }
            Self::Resize => {
                painter.rect_filled(Rect::from_two_pos(at(-1.0, 1.0), at(-0.3, 0.3)), 0.0, colour);
                line(vec![at(-0.3, 0.3), at(0.95, -0.95)]);
                line(vec![at(0.2, -0.95), at(0.95, -0.95), at(0.95, -0.2)]);
            }
            Self::Hidden => line(arc(vec2(0.0, -0.45), vec2(1.12, 1.0), [PI * 0.15, PI * 0.85])),
        }
    }
}
