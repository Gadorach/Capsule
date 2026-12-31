use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{EulerRot, Quat, Vec2, Vec3};

use super::{Bounds, CameraPlace, ViewSide};

/// Highest the camera goes, in radians, just before its top points nowhere.
const HIGHEST: f32 = FRAC_PI_2 - 0.0002;
/// Turn of the camera for each point the mouse moves by, in radians.
const TURN_PER_POINT: f32 = 0.008;
/// What the distance is multiplied by for each notch of the wheel.
const NOTCH_ZOOM: f32 = 0.85;
/// Space left around what is framed, as a share of its size.
const FRAME_MARGIN: f32 = 1.15;
/// Least and greatest distances to what is looked at.
const DISTANCES: [f32; 2] = [0.01, 1.0e6];
/// Vertical field of view of the camera, in degrees.
const FIELD_OF_VIEW: f32 = 35.0;
/// Nearest and farthest distances drawn, as shares of the distance to what is looked at.
const DEPTHS: [f32; 2] = [0.005, 400.0];
/// Turn and height of the camera of a model that has just been opened, in radians.
const FIRST_ANGLES: [f32; 2] = [0.5, 0.3];
/// Squares of the floor along the height of the view, at least.
const LEAST_SQUARES: f32 = 5.0;
/// Largest difference between two angles that are taken as the same.
const SAME_ANGLE: f32 = 0.001;

/// A camera that turns around a place.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OrbitCamera {
    /// What it looks at.
    focus: Vec3,
    /// Its distance to it.
    distance: f32,
    /// Radius of the ball it frames, until the player moves it.
    framed: Option<f32>,
    /// Whether what is far is as large as what is near.
    pub is_flat: bool,
    /// Its turn around Y, in radians.
    turn: f32,
    /// How high it looks from, in radians.
    height: f32,
    /// Whether the player wants a flat view whatever the side is.
    prefers_flat: bool,
}

impl Default for OrbitCamera {
    fn default() -> Self {
        let [turn, height] = FIRST_ANGLES;
        Self {
            focus: Vec3::ZERO,
            distance: 1.0,
            framed: None,
            is_flat: false,
            turn,
            height,
            prefers_flat: false,
        }
    }
}

impl OrbitCamera {
    /// Looks at a place from some distance.
    #[must_use]
    pub fn at(focus: Vec3, distance: f32) -> Self {
        Self {
            focus,
            distance,
            ..Self::default()
        }
    }

    /// What it looks at.
    #[must_use]
    pub const fn focus(&self) -> Vec3 {
        self.focus
    }

    /// Turns around what it looks at as the mouse moves, the view being one with perspective again unless the player
    /// wants it flat.
    pub fn orbit(&mut self, moved: Vec2) {
        if moved == Vec2::ZERO {
            return;
        }
        self.turn = (self.turn - moved.x * TURN_PER_POINT).rem_euclid(TAU);
        self.height = (self.height + moved.y * TURN_PER_POINT).clamp(-HIGHEST, HIGHEST);
        self.is_flat = self.prefers_flat;
    }

    /// Moves along the screen as the mouse moves, so that what is looked at stays under it, `height` being the one of
    /// the screen in points.
    pub fn pan(&mut self, moved: Vec2, height: f32) {
        if moved == Vec2::ZERO {
            return;
        }
        self.framed = None;
        let size = self.seen_height() / height.max(1.0);
        let turn = self.rotation();
        self.focus += turn * Vec3::new(-moved.x * size, moved.y * size, 0.0);
    }

    /// Comes closer by some notches of the wheel, or goes away when there are less than none.
    pub fn zoom(&mut self, notches: f32) {
        self.enlarge(NOTCH_ZOOM.powf(-notches));
    }

    /// Shows what is looked at some times larger.
    pub fn enlarge(&mut self, times: f32) {
        if times == 1.0 || times <= 0.0 {
            return;
        }
        let [nearest, farthest] = DISTANCES;
        self.framed = None;
        self.distance = (self.distance / times).clamp(nearest, farthest);
    }

    /// Looks from a side, without any perspective.
    pub fn look_from(&mut self, side: ViewSide) {
        let [turn, height] = side.angles();
        self.turn = turn;
        self.height = height.clamp(-HIGHEST, HIGHEST);
        self.is_flat = true;
    }

    /// Looks some way, with perspective, without anything to turn the picture upright when it is not.
    pub fn look_along(&mut self, way: Vec3) {
        let way = way.normalize_or(Vec3::NEG_Z);
        self.turn = (-way.x).atan2(-way.z).rem_euclid(TAU);
        self.height = (-way.y).asin().clamp(-HIGHEST, HIGHEST);
        self.is_flat = false;
    }

    /// The side it looks from, if it is exactly one.
    #[must_use]
    pub fn side(&self) -> Option<ViewSide> {
        ViewSide::ALL.into_iter().find(|side| {
            let [turn, height] = side.angles();
            let apart = (self.turn - turn + PI).rem_euclid(TAU) - PI;
            let is_turned = apart.abs() < SAME_ANGLE;
            is_turned && (self.height - height).abs() < SAME_ANGLE
        })
    }

    /// Takes or leaves the perspective.
    pub const fn toggle_flat(&mut self) {
        self.is_flat = !self.is_flat;
        self.prefers_flat = self.is_flat;
    }

    /// Goes where a box is whole on a screen whose width is `aspect_ratio` for a height of 1.
    pub fn frame(&mut self, bounds: &Bounds, aspect_ratio: f32) {
        self.focus = bounds.centre();
        self.framed = Some(bounds.radius().max(DISTANCES[0]) * FRAME_MARGIN);
        self.follow_shape(aspect_ratio);
    }

    /// Keeps what it frames whole when the shape of the screen changes, unless the player has moved it since.
    pub fn follow_shape(&mut self, aspect_ratio: f32) {
        let Some(radius) = self.framed else {
            return;
        };
        let narrowest = aspect_ratio.clamp(f32::EPSILON, 1.0);
        let half_angle = ((FIELD_OF_VIEW.to_radians() / 2.0).tan() * narrowest).atan();
        let [nearest, farthest] = DISTANCES;
        self.distance = (radius / half_angle.sin()).clamp(nearest, farthest);
    }

    /// Length of a square of the floor, so that some of them are seen whatever the distance is.
    #[must_use]
    pub fn square(&self) -> f32 {
        Self::square_for(self.place().height)
    }

    /// Length of a square of the floor for a view that shows some height.
    #[must_use]
    pub fn square_for(height: f32) -> f32 {
        10.0_f32.powf((height / LEAST_SQUARES).log10().floor())
    }

    /// Where the camera is.
    #[must_use]
    pub fn place(&self) -> CameraPlace {
        let backwards = self.rotation() * Vec3::Z;
        CameraPlace {
            eye: self.focus + backwards * self.distance,
            focus: self.focus,
            field_of_view: FIELD_OF_VIEW,
            height: self.seen_height(),
            depths: DEPTHS.map(|share| share * self.distance),
        }
    }

    /// From the axes of the screen, X to the right, Y up and Z backwards, to those of the world.
    #[must_use]
    pub fn rotation(&self) -> Quat {
        Quat::from_euler(EulerRot::YXZ, self.turn, -self.height, 0.0)
    }

    /// Height of what is seen at the distance of what is looked at.
    fn seen_height(&self) -> f32 {
        (FIELD_OF_VIEW.to_radians() / 2.0).tan() * self.distance * 2.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_side_is_seen_from_its_axis() {
        let mut camera = OrbitCamera::default();
        let axes = [
            (ViewSide::Front, Vec3::Z),
            (ViewSide::Back, Vec3::NEG_Z),
            (ViewSide::Right, Vec3::X),
            (ViewSide::Left, Vec3::NEG_X),
            (ViewSide::Top, Vec3::Y),
            (ViewSide::Bottom, Vec3::NEG_Y),
        ];
        assert_eq!(camera.side(), None);
        for (side, axis) in axes {
            camera.look_from(side);
            assert!(camera.place().eye.abs_diff_eq(axis, 1e-3), "{side:?}");
            assert_eq!(camera.side(), Some(side));
            assert!(camera.is_flat);
        }
    }

    #[test]
    fn a_camera_looks_the_way_it_is_told() {
        let mut camera = OrbitCamera::default();
        for way in [Vec3::NEG_Z, Vec3::new(1.0, -0.5, 2.0), Vec3::new(-3.0, 1.0, 0.5)] {
            camera.look_along(way);
            let seen = camera.rotation() * Vec3::NEG_Z;
            assert!(seen.abs_diff_eq(way.normalize(), 1e-3), "{seen} is not {way}");
            assert!(!camera.is_flat);
        }
    }

    #[test]
    fn turning_leaves_a_side_and_its_flat_view() {
        let mut camera = OrbitCamera::default();
        camera.look_from(ViewSide::Front);
        camera.orbit(Vec2::ZERO);
        assert!(camera.is_flat);
        camera.orbit(Vec2::new(10.0, 0.0));
        assert!(!camera.is_flat);
        assert!(camera.place().eye.x < 0.0, "the model follows the mouse");
        camera.toggle_flat();
        camera.orbit(Vec2::new(10.0, 0.0));
        assert!(camera.is_flat, "the player wants it");
    }

    #[test]
    fn a_camera_never_goes_over_the_top() {
        let mut camera = OrbitCamera::default();
        camera.orbit(Vec2::new(0.0, 1.0e4));
        assert!(camera.rotation().mul_vec3(Vec3::Y).y > 0.0);
        assert!((camera.place().eye.y - 1.0).abs() < 1e-3);
    }

    #[test]
    fn what_is_looked_at_stays_under_the_mouse() {
        let mut camera = OrbitCamera::default();
        camera.look_from(ViewSide::Front);
        let height = camera.place().height;
        camera.pan(Vec2::new(50.0, 25.0), 100.0);
        assert!(
            camera
                .focus
                .abs_diff_eq(Vec3::new(-height / 2.0, height / 4.0, 0.0), 1e-5)
        );
    }

    #[test]
    fn a_box_is_whole_whatever_the_shape_of_the_screen_is() {
        let bounds = Bounds {
            minimum: Vec3::splat(-1.0),
            maximum: Vec3::splat(1.0),
        };
        let mut camera = OrbitCamera::default();
        for aspect_ratio in [2.0, 1.0, 0.5, 0.2] {
            camera.frame(&bounds, aspect_ratio);
            let half = (camera.place().height / 2.0 / camera.distance * aspect_ratio.min(1.0)).atan();
            assert!(camera.distance * half.sin() > bounds.radius(), "{aspect_ratio}");
        }
    }

    #[test]
    fn what_is_framed_follows_the_shape_of_the_screen_until_the_camera_is_moved() {
        let bounds = Bounds {
            minimum: Vec3::ZERO,
            maximum: Vec3::ONE,
        };
        let mut camera = OrbitCamera::default();
        camera.frame(&bounds, 2.0);
        let wide = camera.distance;
        camera.follow_shape(1.5);
        assert_eq!(camera.distance, wide);
        camera.zoom(0.0);
        camera.pan(Vec2::ZERO, 100.0);
        camera.orbit(Vec2::ONE);
        camera.follow_shape(0.5);
        let narrow = camera.distance;
        assert!(narrow > wide * 1.5);
        camera.zoom(1.0);
        camera.follow_shape(2.0);
        assert!(camera.distance < narrow && camera.distance > wide);
        camera.frame(&bounds, 0.5);
        camera.pan(Vec2::X, 100.0);
        camera.follow_shape(2.0);
        assert_eq!(camera.distance, narrow);
    }
}
