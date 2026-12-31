use capsule_modelling::view::{OrbitCamera, ViewSide};
use capsule_render::overlay::{OverlayColour, OverlayDepth, OverlayLayer, OverlayLine};
use glam::Vec3;

use super::view_colours::{AXIS_COLOURS, FLOOR_COLOUR, FLOOR_TENS_COLOUR};

/// Squares of the floor on each side of what is looked at.
const FLOOR_SQUARES: i32 = 40;
/// Squares between two brighter lines.
const TENS: i32 = 10;
/// Parts of a line of the floor on each side, which fade one after the other.
const FLOOR_STEPS: i32 = 8;
/// Widths of its lines and of the axes, in points.
const THIN: f32 = 1.0;
const AXIS_WIDTH: f32 = 1.6;

/// The floor, or the plane that faces a camera that looks from a side.
pub fn floor(camera: &OrbitCamera) -> OverlayLayer {
    let side = camera.side().filter(|_| camera.is_flat);
    let (first, second) = match side {
        Some(ViewSide::Front | ViewSide::Back) => (0, 1),
        Some(ViewSide::Right | ViewSide::Left) => (2, 1),
        Some(ViewSide::Top | ViewSide::Bottom) | None => (0, 2),
    };
    let square = camera.square();
    let mut layer = OverlayLayer::new(OverlayDepth::Hidden);
    for (along, across) in [(first, second), (second, first)] {
        let middle = [along, across].map(|axis| (camera.focus()[axis] / square).round() as i32);
        for step in -FLOOR_SQUARES..=FLOOR_SQUARES {
            let position = middle[1] + step;
            let is_axis = position == 0;
            let colour = if is_axis {
                AXIS_COLOURS[along]
            } else if position % TENS == 0 {
                FLOOR_TENS_COLOUR
            } else {
                FLOOR_COLOUR
            };
            let line = FloorLine {
                along,
                across,
                offset: position as f32 * square,
                middle: middle[0] as f32 * square,
                aside: step,
                square,
            };
            let width = if is_axis { AXIS_WIDTH } else { THIN };
            layer.lines.extend(line.parts(colour, width));
        }
    }
    layer
}

/// A line of the floor.
struct FloorLine {
    /// The axis it goes along.
    along: usize,
    /// The other axis of the floor.
    across: usize,
    /// Where it is on that one.
    offset: f32,
    /// Its middle, on the axis it goes along.
    middle: f32,
    /// How many squares it is away from what is looked at.
    aside: i32,
    /// Length of a square.
    square: f32,
}

impl FloorLine {
    /// The line in parts that fade away from what is looked at.
    fn parts(&self, colour: OverlayColour, width: f32) -> impl Iterator<Item = OverlayLine> {
        let reach = FLOOR_SQUARES / FLOOR_STEPS;
        (-FLOOR_STEPS..FLOOR_STEPS).filter_map(move |part| {
            let ends = [part, part + 1].map(|end| end * reach);
            let colours = ends.map(|end| faded(colour, end, self.aside));
            let is_seen = colours.iter().any(|OverlayColour([.., opacity])| *opacity > 0);
            is_seen.then(|| OverlayLine {
                ends: ends.map(|end| {
                    let mut place = Vec3::ZERO;
                    place[self.along] = self.middle + end as f32 * self.square;
                    place[self.across] = self.offset;
                    place
                }),
                colours,
                width,
            })
        })
    }
}

/// The colour of the floor some squares away from what is looked at.
fn faded(colour: OverlayColour, along: i32, across: i32) -> OverlayColour {
    let OverlayColour([.., opacity]) = colour;
    let distance = (along as f32).hypot(across as f32) / FLOOR_SQUARES as f32;
    let share = (1.0 - distance).clamp(0.0, 1.0);
    colour.with_opacity((f32::from(opacity) * share) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_floor_faces_a_camera_that_looks_from_a_side() {
        let mut camera = OrbitCamera::at(Vec3::ZERO, 100.0);
        let flat = |camera: &OrbitCamera, axis: usize| {
            let lines = floor(camera).lines;
            lines
                .iter()
                .flat_map(|line| line.ends)
                .all(|end| end[axis] == 0.0)
        };
        assert!(flat(&camera, 1));
        camera.look_from(ViewSide::Front);
        assert!(flat(&camera, 2));
        camera.look_from(ViewSide::Right);
        assert!(flat(&camera, 0));
    }

    #[test]
    fn the_floor_fades_away_from_what_is_looked_at() {
        assert_eq!(faded(OverlayColour::WHITE, 0, 0), OverlayColour::WHITE);
        assert_eq!(faded(OverlayColour::WHITE, FLOOR_SQUARES, 0).0[3], 0);
        let camera = OrbitCamera::default();
        let axes = floor(&camera).lines;
        let axes = axes.iter().filter(|line| line.width > THIN);
        assert!(axes.clone().count() > 2);
        assert!(axes.flat_map(|line| line.colours).all(|colour| {
            AXIS_COLOURS
                .iter()
                .any(|axis| axis.with_opacity(0) == colour.with_opacity(0))
        }));
    }
}
