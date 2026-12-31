use std::f32::consts::{PI, TAU};

use glam::{Quat, Vec2, Vec3};

use super::{GestureConstraint, GestureKind, GestureView, NumberEntry, TransformStep};

/// Angle of a step of a turn, in degrees.
const TURN_STEP: f32 = 5.0;
/// Size of a step of a change of size.
const SCALE_STEP: f32 = 0.1;
/// Nearest the mouse starts from the pivot, in points, so that a size does not change too fast.
const NEAREST: f32 = 24.0;
/// Share of the way of the mouse that counts while the gesture is slowed down.
const SLOW: f32 = 0.1;

/// A move, a turn or a change of size that is being done.
#[derive(Debug, Clone, PartialEq)]
pub struct TransformGesture {
    /// What it does.
    pub kind: GestureKind,
    /// What it is kept to.
    pub constraint: GestureConstraint,
    /// Its axes.
    pub axes: Quat,
    /// The number that has been typed.
    pub number: NumberEntry,
    /// Its middle.
    pivot: Vec3,
    /// Where the mouse would be if it had never been slowed down, in points.
    mouse: Vec2,
    /// Where the mouse was at the start, and then the last time.
    start: Vec2,
    last: Vec2,
    /// How far it has turned, in radians.
    turned: f32,
}

impl TransformGesture {
    /// Starts a gesture where the mouse is.
    #[must_use]
    pub fn new(kind: GestureKind, pivot: Vec3, mouse: Vec2) -> Self {
        Self {
            kind,
            constraint: GestureConstraint::Free,
            axes: Quat::IDENTITY,
            number: NumberEntry::default(),
            pivot,
            mouse,
            start: mouse,
            last: mouse,
            turned: 0.0,
        }
    }

    /// Its middle.
    #[must_use]
    pub const fn pivot(&self) -> Vec3 {
        self.pivot
    }

    /// Keeps the gesture to an axis, or to the two others, or leaves it free when it already was so.
    pub fn constrain(&mut self, constraint: GestureConstraint) {
        self.constraint = if self.constraint == constraint {
            GestureConstraint::Free
        } else {
            constraint
        };
    }

    /// Follows the mouse, ten times slower when it is asked.
    pub fn follow(&mut self, view: &GestureView, is_slow: bool) {
        let speed = if is_slow { SLOW } else { 1.0 };
        let before = self.mouse;
        self.mouse += (view.mouse - self.last) * speed;
        self.last = view.mouse;
        if let Some(centre) = view.space.place(self.pivot) {
            let angle = |mouse: Vec2| (mouse - centre.position).to_angle();
            let turned = angle(self.mouse) - angle(before);
            // The shortest way between two angles, the screen going down.
            self.turned -= (turned + PI).rem_euclid(TAU) - PI;
        }
    }

    /// What the gesture has done.
    #[must_use]
    pub fn step(&self, view: &GestureView) -> TransformStep {
        let still = TransformStep {
            pivot: self.pivot,
            axes: self.axes,
            ..TransformStep::default()
        };
        match self.kind {
            GestureKind::Move => TransformStep {
                translation: self.axes * self.translation(view),
                ..still
            },
            GestureKind::Turn => TransformStep {
                rotation: self.rotation(view),
                ..still
            },
            GestureKind::Scale => TransformStep {
                scale: self.scale(view),
                ..still
            },
        }
    }

    /// The values of the gesture, as the player reads them: a length for each axis, an angle in degrees or a size.
    #[must_use]
    pub fn values(&self, view: &GestureView) -> Vec<f32> {
        let step = self.step(view);
        let axes = (0..3).filter(|axis| self.constraint.allows(*axis));
        match self.kind {
            GestureKind::Move => {
                let translation = self.axes.inverse() * step.translation;
                axes.map(|axis| translation[axis]).collect()
            }
            GestureKind::Turn => vec![self.angle(view).to_degrees()],
            GestureKind::Scale => axes.map(|axis| step.scale[axis]).collect(),
        }
    }

    /// How far the mouse has come towards the middle, as a length around it, or the number that has been typed.
    #[must_use]
    pub fn approach(&self, view: &GestureView) -> f32 {
        self.number.value().unwrap_or_else(|| {
            let centre = view
                .space
                .place(self.pivot)
                .map_or(self.start, |place| place.position);
            let [start, now] = [self.start, self.mouse].map(|mouse| mouse.distance(centre));
            (start - now) * view.space.point_length(self.pivot)
        })
    }

    /// How far the mouse has gone along a line, as a share of its length, or the number that has been typed.
    #[must_use]
    pub fn along(&self, view: &GestureView, ends: [Vec3; 2]) -> f32 {
        self.number.value().unwrap_or_else(|| {
            let [start, end] =
                ends.map(|end| view.space.place(end).map_or(self.start, |place| place.position));
            let share = (self.mouse - self.start).dot(end - start) / start.distance_squared(end);
            if share.is_finite() { share } else { 0.0 }
        })
    }

    /// How far it moves along each of its axes.
    fn translation(&self, view: &GestureView) -> Vec3 {
        let axis =
            |axis: usize| self.axes * Vec3::from_array(std::array::from_fn(|other| f32::from(other == axis)));
        if let Some(value) = self.number.value() {
            let first = (0..3)
                .find(|axis| self.constraint.allows(*axis))
                .unwrap_or_default();
            let mut translation = Vec3::ZERO;
            translation[first] = value;
            return translation;
        }
        let [start, end] = [self.start, self.mouse].map(|mouse| view.space.ray(mouse));
        let on_plane = |normal: Vec3| {
            let start = start.at(start.plane_distance(self.pivot, normal)?);
            Some(end.at(end.plane_distance(self.pivot, normal)?) - start)
        };
        let moved = match self.constraint {
            GestureConstraint::Free => on_plane(view.forward),
            GestureConstraint::Plane(still) => on_plane(axis(still)),
            GestureConstraint::Axis(only) => {
                let line = axis(only);
                let start = start.closest_on_line(self.pivot, line);
                start.and_then(|start| Some(end.closest_on_line(self.pivot, line)? - start))
            }
        };
        let moved = self.axes.inverse() * moved.unwrap_or(Vec3::ZERO);
        let moved = Vec3::from_array(std::array::from_fn(|axis| {
            if self.constraint.allows(axis) {
                moved[axis]
            } else {
                0.0
            }
        }));
        if view.snaps {
            (moved / view.step).round() * view.step
        } else {
            moved
        }
    }

    fn angle(&self, view: &GestureView) -> f32 {
        if let Some(degrees) = self.number.value() {
            return degrees.to_radians();
        }
        let step = TURN_STEP.to_radians();
        if view.snaps {
            (self.turned / step).round() * step
        } else {
            self.turned
        }
    }

    fn rotation(&self, view: &GestureView) -> Quat {
        let towards_eye = -view.forward;
        let axis = match self.constraint {
            GestureConstraint::Free => return Quat::from_axis_angle(towards_eye, self.angle(view)),
            GestureConstraint::Axis(axis) | GestureConstraint::Plane(axis) => axis,
        };
        let mut line = Vec3::ZERO;
        line[axis] = 1.0;
        let line = self.axes * line;
        // The mouse turns what it sees: an axis that goes away from the camera turns the other way.
        let is_away = line.dot(towards_eye) < 0.0 && self.number.value().is_none();
        let angle = self.angle(view);
        Quat::from_axis_angle(line, if is_away { -angle } else { angle })
    }

    fn scale(&self, view: &GestureView) -> Vec3 {
        let size = self.number.value().unwrap_or_else(|| {
            let centre = view
                .space
                .place(self.pivot)
                .map_or(self.start, |place| place.position);
            let [start, now] = [self.start, self.mouse].map(|mouse| mouse - centre);
            let size = 1.0 + (now.length() - start.length()) / start.length().max(NEAREST);
            // Going to the other side of the pivot turns things inside out.
            let is_across = start.length() >= NEAREST && now.dot(start) < 0.0;
            let size = if is_across { -size } else { size };
            if view.snaps {
                (size / SCALE_STEP).round() * SCALE_STEP
            } else {
                size
            }
        });
        Vec3::from_array(std::array::from_fn(|axis| {
            if self.constraint.allows(axis) { size } else { 1.0 }
        }))
    }
}

#[cfg(test)]
mod tests {
    use glam::Mat4;

    use super::*;
    use crate::view::ViewSpace;

    /// A flat view of 200 by 200 points that looks at the origin from Z, with 10 points for a length of 1.
    fn view(mouse: Vec2) -> GestureView {
        let matrix = Mat4::from_translation(Vec3::Z * 0.5) * Mat4::from_scale(Vec3::new(0.1, 0.1, 0.01));
        GestureView {
            space: ViewSpace::new(matrix, Vec2::ZERO, Vec2::splat(200.0)),
            forward: Vec3::NEG_Z,
            mouse,
            snaps: false,
            step: 1.0,
        }
    }

    fn done(kind: GestureKind, change: impl Fn(&mut TransformGesture), mouse: Vec2) -> TransformStep {
        let mut gesture = TransformGesture::new(kind, Vec3::ZERO, Vec2::new(150.0, 100.0));
        change(&mut gesture);
        gesture.follow(&view(mouse), false);
        gesture.step(&view(mouse))
    }

    #[test]
    fn a_move_follows_the_mouse() {
        let there = Vec2::new(170.0, 60.0);
        let free = done(GestureKind::Move, |_| {}, there);
        assert!(
            free.translation.abs_diff_eq(Vec3::new(2.0, 4.0, 0.0), 1e-3),
            "{free:?}"
        );
        let across = done(
            GestureKind::Move,
            |gesture| gesture.constrain(GestureConstraint::Axis(1)),
            there,
        );
        assert!(across.translation.abs_diff_eq(Vec3::Y * 4.0, 1e-3), "{across:?}");
    }

    #[test]
    fn a_number_is_worth_more_than_the_mouse() {
        let typed = |gesture: &mut TransformGesture| {
            gesture.constrain(GestureConstraint::Axis(2));
            assert!(gesture.number.write('3') && gesture.number.write('-'));
        };
        let there = Vec2::new(10.0, 20.0);
        assert_eq!(done(GestureKind::Move, typed, there).translation, Vec3::Z * -3.0);
        assert_eq!(
            done(GestureKind::Scale, typed, there).scale,
            Vec3::new(1.0, 1.0, -3.0)
        );
        let turned = done(GestureKind::Turn, typed, there).rotation;
        assert!(turned.abs_diff_eq(Quat::from_rotation_z(-3.0_f32.to_radians()), 1e-6));
    }

    #[test]
    fn a_turn_goes_around_with_the_mouse() {
        let up = Vec2::new(100.0, 50.0);
        let turned = done(GestureKind::Turn, |_| {}, up).rotation * Vec3::X;
        assert!(turned.abs_diff_eq(Vec3::Y, 1e-5), "{turned}");
        let mut gesture = TransformGesture::new(GestureKind::Turn, Vec3::ZERO, Vec2::new(150.0, 100.0));
        for mouse in [
            [100.0, 50.0],
            [50.0, 100.0],
            [100.0, 150.0],
            [150.0, 100.0],
            [100.0, 50.0],
        ] {
            gesture.follow(&view(mouse.into()), false);
        }
        assert!((gesture.values(&view(up))[0] - 450.0).abs() < 1e-2);
    }

    #[test]
    fn a_size_is_how_far_the_mouse_is() {
        let grown = done(GestureKind::Scale, |_| {}, Vec2::new(200.0, 100.0));
        assert!(grown.scale.abs_diff_eq(Vec3::splat(2.0), 1e-4));
        let flat = done(
            GestureKind::Scale,
            |gesture| gesture.constrain(GestureConstraint::Plane(1)),
            Vec2::new(125.0, 100.0),
        );
        assert!(flat.scale.abs_diff_eq(Vec3::new(0.5, 1.0, 0.5), 1e-4));
        let turned = done(GestureKind::Scale, |_| {}, Vec2::new(50.0, 100.0));
        assert!(turned.scale.abs_diff_eq(Vec3::splat(-1.0), 1e-4));
    }

    #[test]
    fn a_step_is_whole_when_it_snaps() {
        let mut gesture = TransformGesture::new(GestureKind::Move, Vec3::ZERO, Vec2::ZERO);
        let there = GestureView {
            snaps: true,
            ..view(Vec2::new(27.0, 0.0))
        };
        gesture.follow(&there, false);
        assert_eq!(gesture.values(&there), [3.0, 0.0, 0.0]);
    }

    #[test]
    fn the_same_constraint_twice_frees_the_gesture() {
        let mut gesture = TransformGesture::new(GestureKind::Move, Vec3::ZERO, Vec2::ZERO);
        gesture.constrain(GestureConstraint::Axis(0));
        gesture.constrain(GestureConstraint::Plane(0));
        assert_eq!(gesture.constraint, GestureConstraint::Plane(0));
        gesture.constrain(GestureConstraint::Plane(0));
        assert_eq!(gesture.constraint, GestureConstraint::Free);
    }

    #[test]
    fn the_mouse_gives_lengths() {
        let mut gesture = TransformGesture::new(GestureKind::Move, Vec3::ZERO, Vec2::new(150.0, 100.0));
        let there = view(Vec2::new(120.0, 100.0));
        gesture.follow(&there, false);
        assert!((gesture.approach(&there) - 3.0).abs() < 1e-3);
        let line = [Vec3::NEG_X * 5.0, Vec3::X * 5.0];
        assert!((gesture.along(&there, line) + 0.3).abs() < 1e-3);
        gesture.number.write('2');
        assert_eq!(
            (gesture.approach(&there), gesture.along(&there, line)),
            (2.0, 2.0)
        );
    }
}
