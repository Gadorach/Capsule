use std::f32::consts::TAU;

use capsule_modelling::transform::GestureKind;
use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, StrokeKind};
use glam::{Quat, Vec2, Vec3};

use super::Handle;
use crate::free_view::{AXIS_COLOURS, WorkView};

/// Length of the arrows and radius of the rings, in points when they face the camera.
const REACH: f32 = 78.0;
/// Sides of a ring.
const RING_SIDES: u8 = 48;
/// Greatest distance between the mouse and what it takes, in points.
const GRIP: f32 = 8.0;
/// Least length of an arrow the mouse can take, in points, those that point to the camera being out of reach.
const LEAST_REACH: f32 = 14.0;
/// Radius of the handle of the whole piece, in points.
const MIDDLE_RADIUS: f32 = 7.0;
const LINE_WIDTH: f32 = 2.5;
const HELD_WIDTH: f32 = 4.5;
/// Length and half width of the point of an arrow.
const POINT: [f32; 2] = [13.0, 5.0];
/// Side of the box at the end of an axis.
const BOX_SIDE: f32 = 10.0;
const MIDDLE: Color32 = Color32::from_rgb(236, 238, 244);
/// The handle under the mouse.
const HELD: Color32 = Color32::from_rgb(255, 214, 90);

/// The handles of a piece, where they are on the screen.
#[derive(Debug, Clone, PartialEq)]
pub struct PieceHandles {
    kind: GestureKind,
    middle: Pos2,
    /// The line of each axis, from the piece to its end or all around it.
    axes: [Vec<Pos2>; 3],
}

impl PieceHandles {
    /// The handles of a piece whose place in the world is `pivot`, or nothing when it is behind the camera.
    pub fn new(kind: GestureKind, pivot: Vec3, axes: Quat, view: &WorkView) -> Option<Self> {
        let place = |place: Vec3| {
            let Vec2 { x, y } = view.space.place(place)?.position;
            Some(Pos2::new(x, y))
        };
        let middle = place(pivot)?;
        let reach = view.space.point_length(pivot) * REACH;
        let lines = std::array::from_fn(|axis| {
            let mut ways = Vec3::AXES;
            ways.rotate_left(axis);
            let [own, second, third] = ways.map(|way| axes * way * reach);
            match kind {
                GestureKind::Turn => (0..=RING_SIDES)
                    .filter_map(|side| {
                        let (up, along) = (f32::from(side) / f32::from(RING_SIDES) * TAU).sin_cos();
                        place(pivot + second * along + third * up)
                    })
                    .collect(),
                GestureKind::Move | GestureKind::Scale => {
                    [pivot, pivot + own].into_iter().filter_map(place).collect()
                }
            }
        });
        Some(Self {
            kind,
            middle,
            axes: lines,
        })
    }

    /// The handle the mouse can take at a place.
    pub fn at(&self, mouse: Pos2) -> Option<Handle> {
        if self.kind != GestureKind::Turn && mouse.distance(self.middle) <= MIDDLE_RADIUS {
            return Some(Handle::Middle);
        }
        let axes = self.axes.iter().enumerate();
        let near = axes
            .filter(|(_, line)| self.is_in_reach(line))
            .map(|(axis, line)| {
                let sides = line.windows(2);
                let distances = sides.map(|ends| distance([ends[0], ends[1]], mouse));
                (distances.fold(f32::INFINITY, f32::min), axis)
            });
        near.filter(|(distance, _)| *distance <= GRIP)
            .min_by(|(first, _), (second, _)| first.total_cmp(second))
            .map(|(_, axis)| Handle::Axis(axis))
    }

    /// Whether the line of an axis is long enough on the screen.
    fn is_in_reach(&self, line: &[Pos2]) -> bool {
        let end = line.last().map_or(0.0, |end| end.distance(self.middle));
        self.kind == GestureKind::Turn || end >= LEAST_REACH
    }

    /// Draws them, the one that is held or under the mouse being brighter.
    pub fn paint(&self, painter: &Painter, held: Option<Handle>) {
        for (axis, line) in self.axes.iter().enumerate() {
            let is_held = held == Some(Handle::Axis(axis));
            let [red, green, blue, alpha] = AXIS_COLOURS[axis].0;
            let own = Color32::from_rgba_unmultiplied(red, green, blue, alpha);
            let colour = if is_held { HELD } else { own };
            let width = if is_held { HELD_WIDTH } else { LINE_WIDTH };
            painter.add(Shape::line(line.clone(), Stroke::new(width, colour)));
            let Some(end) = line.last().filter(|_| self.is_in_reach(line)) else {
                continue;
            };
            match self.kind {
                GestureKind::Move => {
                    let [length, side] = POINT;
                    let ahead = (*end - self.middle).normalized();
                    let points = vec![
                        *end + ahead * length,
                        *end + ahead.rot90() * side,
                        *end - ahead.rot90() * side,
                    ];
                    painter.add(Shape::convex_polygon(points, colour, Stroke::NONE));
                }
                GestureKind::Scale => {
                    let end = Rect::from_center_size(*end, egui::Vec2::splat(BOX_SIDE));
                    painter.rect_filled(end, 0.0, colour);
                }
                GestureKind::Turn => {}
            }
        }
        let is_held = held == Some(Handle::Middle);
        let stroke = Stroke::new(LINE_WIDTH, if is_held { HELD } else { MIDDLE });
        match self.kind {
            GestureKind::Move => _ = painter.circle_stroke(self.middle, MIDDLE_RADIUS, stroke),
            GestureKind::Scale => {
                let middle = Rect::from_center_size(self.middle, egui::Vec2::splat(BOX_SIDE));
                painter.rect_stroke(middle, 0.0, stroke, StrokeKind::Middle);
            }
            GestureKind::Turn => {}
        }
    }
}

/// Distance of a place to a line between two others.
fn distance([start, end]: [Pos2; 2], place: Pos2) -> f32 {
    let line = end - start;
    let length = line.length_sq();
    let share = if length > 0.0 {
        ((place - start).dot(line) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (start + line * share).distance(place)
}

#[cfg(test)]
mod tests {
    use capsule_model::scene::{Framing, ScreenPart};
    use capsule_modelling::view::{OrbitCamera, ViewSide, ViewSpace};

    use super::*;
    use crate::free_view::camera_view;

    const SIZE: f32 = 600.0;

    fn view() -> WorkView {
        let mut camera = OrbitCamera::at(Vec3::ZERO, 100.0);
        camera.look_from(ViewSide::Front);
        let framing = Framing::new(ScreenPart::WHOLE, 1.0);
        let seen = camera_view(&camera, framing);
        let matrix = seen.lens.projection(framing) * seen.view();
        WorkView {
            space: ViewSpace::new(matrix, Vec2::ZERO, Vec2::splat(SIZE)),
            camera,
            mouse: Pos2::ZERO,
        }
    }

    #[test]
    fn the_mouse_takes_the_axis_it_is_on() {
        let handles = PieceHandles::new(GestureKind::Move, Vec3::ZERO, Quat::IDENTITY, &view());
        let handles = handles.expect("something in front of the camera");
        let middle = Pos2::new(SIZE / 2.0, SIZE / 2.0);
        let at = |x: f32, y: f32| handles.at(middle + egui::vec2(x, y));
        assert_eq!(at(0.0, 0.0), Some(Handle::Middle));
        assert_eq!(at(40.0, 3.0), Some(Handle::Axis(0)));
        assert_eq!(at(-3.0, -40.0), Some(Handle::Axis(1)));
        assert_eq!(at(-40.0, 40.0), None);
    }

    #[test]
    fn a_ring_is_taken_all_around_the_piece() {
        let handles = PieceHandles::new(GestureKind::Turn, Vec3::ZERO, Quat::IDENTITY, &view());
        let handles = handles.expect("something in front of the camera");
        let middle = Pos2::new(SIZE / 2.0, SIZE / 2.0);
        let ring = handles.axes[2][0].distance(middle);
        let diagonal = egui::Vec2::splat(ring / 2.0_f32.sqrt());
        assert_eq!(handles.at(middle + diagonal), Some(Handle::Axis(2)));
        assert_eq!(handles.at(middle - diagonal), Some(Handle::Axis(2)));
        assert_eq!(handles.at(middle + diagonal * 0.5), None);
    }
}
