use capsule_content::definition::audio::SoundPlacement;
use capsule_model::scene::Framing;
use capsule_render::scene::CameraView;
use glam::Vec3;

/// How a sound is heard.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SoundPlace {
    /// How loud it is, from 0 to 1.
    pub volume: f32,
    /// Its place from the left, -1, to the right, 1.
    pub pan: f32,
}

impl SoundPlace {
    /// How a sound that comes from nowhere is heard.
    pub const fn everywhere() -> Self {
        Self {
            volume: 1.0,
            pan: 0.0,
        }
    }
}

/// Where a battle is heard from: the cameras of the players.
#[derive(Debug, Clone, PartialEq)]
pub struct Listener {
    /// How the distance changes the sounds.
    pub placement: SoundPlacement,
    /// The camera of each picture on the screen.
    pub cameras: Vec<CameraView>,
    /// How the picture is framed, which the sides of the sounds are measured on.
    pub framing: Framing,
}

impl Listener {
    /// How a sound made somewhere is heard.
    ///
    /// The nearest camera hears it, and it only has a side when there is a single picture.
    pub fn place(&self, position: Vec3) -> SoundPlace {
        let distances = self.cameras.iter().map(|camera| camera.eye.distance(position));
        let distance = distances.min_by(f32::total_cmp);
        let SoundPlacement {
            steps,
            step_distance,
            most_lost_steps,
            ..
        } = self.placement;
        let lost = distance.map_or(most_lost_steps, |distance| {
            (distance / step_distance).min(most_lost_steps).trunc()
        });
        SoundPlace {
            volume: (steps - lost) / steps,
            pan: match self.cameras.as_slice() {
                [camera] => side(camera, self.framing, position),
                _ => 0.0,
            },
        }
    }

    /// How a near sound is heard by the player who is the unit that makes it.
    pub fn near_place(&self, position: Vec3) -> SoundPlace {
        let nearest = self.cameras.iter().min_by(|first, second| {
            let distance = |camera: &CameraView| camera.eye.distance(position);
            distance(first).total_cmp(&distance(second))
        });
        self.place(nearest.map_or(position, |camera| {
            camera.eye.lerp(position, self.placement.near_share)
        }))
    }
}

/// The place across the picture of something, what is behind the camera having the side it would have in front of it.
fn side(camera: &CameraView, framing: Framing, position: Vec3) -> f32 {
    let seen = camera.view().transform_point3(position);
    let seen = seen.with_z(-seen.z.abs());
    let place = camera.lens.projection(framing).project_point3(seen);
    if place.x.is_finite() {
        place.x.clamp(-1.0, 1.0)
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use capsule_render::scene::{Lens, LensShape};

    use super::*;

    fn camera(eye: Vec3) -> CameraView {
        CameraView {
            eye,
            focus: eye - Vec3::Z,
            roll: 0.0,
            lens: Lens {
                shape: LensShape::Perspective { field_of_view: 90.0 },
                near: 1.0,
                far: 10_000.0,
            },
        }
    }

    fn listener(cameras: Vec<CameraView>) -> Listener {
        Listener {
            placement: SoundPlacement {
                steps: 127.0,
                step_distance: 40.0,
                most_lost_steps: 95.0,
                near_share: 0.2,
            },
            cameras,
            framing: Framing::default(),
        }
    }

    #[test]
    fn a_sound_loses_a_step_for_each_distance_and_never_all_of_them() {
        let listener = listener(vec![camera(Vec3::ZERO)]);
        let steps = |distance: f32| (listener.place(Vec3::Z * -distance).volume * 127.0).round();
        assert_eq!([steps(39.0), steps(41.0), steps(1000.0)], [127.0, 126.0, 102.0]);
        assert_eq!([steps(3800.0), steps(1.0e6)], [32.0, 32.0]);
    }

    #[test]
    fn a_sound_has_the_side_of_the_picture_even_from_behind() {
        let listener = listener(vec![camera(Vec3::ZERO)]);
        let pan = |x: f32, z: f32| listener.place(Vec3::new(x, 0.0, z)).pan;
        assert!((pan(200.0, -300.0) - 0.5).abs() < 1e-3);
        assert!((pan(200.0, 300.0) - 0.5).abs() < 1e-3);
        assert_eq!(pan(-9000.0, -300.0), -1.0);
    }

    #[test]
    fn the_nearest_of_several_cameras_hears_without_any_side() {
        let listener = listener(vec![camera(Vec3::ZERO), camera(Vec3::X * 1000.0)]);
        let place = listener.place(Vec3::X * 1000.0 - Vec3::Z * 41.0);
        assert_eq!((place.volume * 127.0).round(), 126.0);
        assert_eq!(place.pan, 0.0);
    }

    #[test]
    fn a_near_sound_is_a_part_of_the_way_from_the_camera() {
        let listener = listener(vec![camera(Vec3::ZERO)]);
        let place = listener.near_place(Vec3::Z * -1000.0);
        assert_eq!((place.volume * 127.0).round(), 122.0);
    }
}
