use glam::{Mat4, Vec2, Vec3};

use super::{ScreenPlace, SightRay};

/// Depth of the nearest and of the farthest places seen.
const DEPTHS: [f32; 2] = [1.0, 0.0];

/// Goes from the places of a model to those of the screen, and back.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewSpace {
    matrix: Mat4,
    inverse: Mat4,
    corner: Vec2,
    size: Vec2,
}

impl ViewSpace {
    /// A view whose `matrix` goes from the world to a square from -1 to 1, shown on a rectangle of the screen.
    #[must_use]
    pub fn new(matrix: Mat4, corner: Vec2, size: Vec2) -> Self {
        Self {
            matrix,
            inverse: matrix.inverse(),
            corner,
            size: size.max(Vec2::ONE),
        }
    }

    /// Where a place is, or nothing when it is behind the camera.
    #[must_use]
    pub fn place(&self, place: Vec3) -> Option<ScreenPlace> {
        let seen = self.matrix * place.extend(1.0);
        if seen.w <= 0.0 {
            return None;
        }
        let share = (seen.truncate() / seen.w).truncate() * Vec2::new(1.0, -1.0);
        Some(ScreenPlace {
            position: self.corner + (share + Vec2::ONE) / 2.0 * self.size,
            depth: seen.z / seen.w,
        })
    }

    /// What is under a position of the screen.
    #[must_use]
    pub fn ray(&self, position: Vec2) -> SightRay {
        let share = (position - self.corner) / self.size * 2.0 - Vec2::ONE;
        let [near, far] = DEPTHS.map(|depth| {
            let place = Vec3::new(share.x, -share.y, depth);
            self.inverse.project_point3(place)
        });
        SightRay {
            origin: near,
            direction: (far - near).normalize_or(Vec3::NEG_Z),
        }
    }

    /// Length in the world of a point of the screen, at a place.
    #[must_use]
    pub fn point_length(&self, place: Vec3) -> f32 {
        let seen = self.matrix * place.extend(1.0);
        let moved = seen + (Vec3::X * seen.w * 2.0 / self.size.x).extend(0.0);
        let moved = self.inverse * moved;
        (moved.truncate() / moved.w).distance(place)
    }
}

#[cfg(test)]
mod tests {
    use glam::camera::rh::{proj::directx, view};

    use super::*;

    const CORNER: Vec2 = Vec2::new(100.0, 50.0);
    const SIZE: Vec2 = Vec2::new(400.0, 200.0);

    fn space() -> ViewSpace {
        let projection = directx::perspective(std::f32::consts::FRAC_PI_2, 2.0, 1000.0, 0.1);
        let view = view::look_at_mat4(Vec3::Z * 10.0, Vec3::ZERO, Vec3::Y);
        ViewSpace::new(projection * view, CORNER, SIZE)
    }

    #[test]
    fn the_middle_of_the_view_is_what_the_camera_looks_at() {
        let place = space().place(Vec3::ZERO).expect("a place");
        assert!(place.position.abs_diff_eq(CORNER + SIZE / 2.0, 1e-3));
        let nearer = space().place(Vec3::Z).expect("a place");
        assert!(nearer.depth > place.depth);
        assert_eq!(space().place(Vec3::Z * 11.0), None);
    }

    #[test]
    fn the_ray_of_a_place_goes_through_it() {
        let place = Vec3::new(3.0, -2.0, 1.0);
        let position = space().place(place).expect("a place").position;
        let ray = space().ray(position);
        let along = ray.at((place - ray.origin).length());
        assert!(along.abs_diff_eq(place, 1e-3), "{along}");
    }

    #[test]
    fn a_point_of_the_screen_covers_more_of_what_is_far() {
        // 200 points show 20 units at a distance of 10.
        assert!((space().point_length(Vec3::ZERO) - 0.1).abs() < 1e-4);
        assert!((space().point_length(Vec3::Z * -10.0) - 0.2).abs() < 1e-4);
    }
}
