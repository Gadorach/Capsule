//! Vertical tracking is independent of the heading used by movement and AI.
//! Keep both aim points inside the lens even when the lock passes overhead.
use capsule_content::definition::borg::BorgCamera;
use capsule_simulation::angle::Heading;
use glam::Vec3;

// With a 49° vertical field of view this leaves room around both centres
// for the player's body and the rotating target mark.
const MARGIN: f32 = 12_f32.to_radians();
const MAX_PITCH: f32 = 67.5_f32.to_radians();

#[derive(Default)]
pub struct Follow {
    pub eye: Vec3,
    pub focus: Vec3,
    anchor: Vec3,
    pitch: f32,
    back: f32,
}

impl Follow {
    pub(super) fn follow(
        &mut self,
        origin: Vec3,
        target: Option<Vec3>,
        heading: Heading,
        distance: f32,
        camera: &BorgCamera,
        snap: bool,
    ) {
        let ahead = heading.vector();
        let gap = target.map_or(Vec3::ZERO, |point| point - origin);
        let forward = gap.dot(ahead);
        // Lower the eye to look up at flyers, raise it to look down from
        // the air. Keep some clearance above the player on level ground.
        let rise = (0.54 - gap.y / (distance + forward.max(0.))).clamp(0.05, 1.6);
        let wanted = origin + Vec3::Y * distance * rise;
        self.anchor = if snap {
            wanted
        } else {
            self.anchor.lerp(wanted, 0.25)
        };
        let lag = (self.anchor - origin).with_y(0.).clamp_length_max(distance * 0.2);
        let height = (self.anchor.y - origin.y).clamp(distance * 0.05, distance * 1.6);
        self.anchor = origin + lag + Vec3::Y * height;
        let offset = lag.dot(ahead);
        // Keep the current yaw during a target switch. Do not zoom out to
        // chase a target still behind the player.
        let tracking = target.is_some() && forward >= -0.25 * distance;
        // Compare the angle between the sight lines by cross and dot
        // products. Only the final eye position needs trigonometry.
        let separation = (2. * MARGIN).tan();
        let steepest = (MAX_PITCH + MARGIN).tan();
        let fits = |back: f32| {
            let a = back - offset;
            let b = a + forward;
            let y = gap.y - height;
            (a * y + b * height).abs() <= separation * (a * b - height * y) && y.abs() <= steepest * b
        };
        // Test the actual eased distance. For a target far below us, both
        // near and far views can fit while an intermediate distance cannot.
        let mut required = if snap {
            distance
        } else {
            distance.max(self.back + (distance - self.back) * 0.15)
        };
        if tracking && !fits(required) {
            // A close vertical separation cannot be framed by pitching
            // alone. Bracket a safe distance, then find the nearest fit.
            let mut lo = required;
            let mut hi = required + 5. * (height + gap.y.abs());
            for _ in 0..9 {
                let mid = (lo + hi) * 0.5;
                if fits(mid) {
                    hi = mid;
                } else {
                    lo = mid;
                }
            }
            required = hi;
        }
        self.back = required;
        let player = (-height).atan2(self.back - offset);
        let other = (gap.y - height).atan2(self.back - offset + forward);
        let wanted = if tracking {
            let low = camera.lowest_target.clamp(0., MARGIN.to_degrees());
            let high = camera.highest_target.clamp(low, MARGIN.to_degrees());
            (other - ((low + high) * 0.5).to_radians()).max((player + other) * 0.5)
        } else {
            -0.36_f32.atan()
        };
        let next = if snap {
            wanted
        } else {
            self.pitch + (wanted - self.pitch) * 0.22
        };
        let (low, high) = if tracking {
            (player.max(other) - MARGIN, player.min(other) + MARGIN)
        } else {
            (player - MARGIN, player + MARGIN)
        };
        self.pitch = next.max(low).min(high).clamp(-MAX_PITCH, MAX_PITCH);
        self.eye = self.anchor - ahead * self.back;
        self.focus = self.eye + (ahead + Vec3::Y * self.pitch.tan()) * self.back;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use capsule_content::definition::borg::EndView;
    use glam::camera::rh::{proj::opengl, view};

    fn lens() -> BorgCamera {
        BorgCamera {
            height: 50.,
            minimum_distance: 200.,
            maximum_distance: 400.,
            lowest_target: 5.7,
            highest_target: 12.7,
            end: EndView {
                height: 0.,
                start_distance: 0.,
                end_distance: 0.,
                sides: [0.; 2],
            },
        }
    }

    #[test]
    fn tracks_elevation_through_overhead_crossings_and_dives() {
        let mut cam = Follow::default();
        let heading = Heading::from_degrees(60.);
        for (i, (ahead, above)) in [
            (800., 0.),
            (800., 1000.),
            (50., 1200.),
            (0., 1600.),
            (0., -1600.),
            (200., -950.),
            (2500., 500.),
            (0., 0.),
            (500., 0.),
        ]
        .into_iter()
        .enumerate()
        {
            let origin = Vec3::new(42., 1900. - above * 0.5, 100.);
            let target = origin + heading.vector() * ahead + Vec3::Y * above;
            for tick in 0..30 {
                cam.follow(origin, Some(target), heading, 400., &lens(), i == 0 && tick == 0);
                let vp = opengl::perspective(49f32.to_radians(), 960. / 544., 8., 100000.)
                    * view::look_at_mat4(cam.eye, cam.focus, Vec3::Y);
                for point in [origin, target] {
                    let clip = vp * point.extend(1.);
                    assert!(
                        clip.w > 8. && clip.y.abs() < 0.55 * clip.w && clip.x.abs() < 0.8 * clip.w,
                        "case {i} tick {tick}: {clip:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn releasing_lock_restores_the_usual_view() {
        let mut cam = Follow::default();
        cam.follow(
            Vec3::ZERO,
            Some(Vec3::Y * 1400.),
            Heading::default(),
            400.,
            &lens(),
            true,
        );
        assert!(cam.focus.y > cam.eye.y);
        for _ in 0..100 {
            cam.follow(Vec3::ZERO, None, Heading::default(), 400., &lens(), false);
        }
        assert!((cam.eye - Vec3::new(0., 216., -400.)).length() < 0.1);
        assert!((cam.pitch + 0.36_f32.atan()).abs() < 0.001);
    }
}
