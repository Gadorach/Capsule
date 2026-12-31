use capsule_content::definition::{
    AroundView, AwaitedUnits, CameraPath, FrontView, PathStep, PathSubject, PathWay,
};
use capsule_simulation::angle::Heading;
use glam::{Quat, Vec3};

use super::{AskedView, CameraLook, PathSight, SeenSubject};

/// A camera that shows something for a while instead of following its unit.
#[derive(Debug, Clone, PartialEq)]
pub struct PathCamera {
    path: CameraPath,
    /// What the plan of the battle asks for, if it does.
    asked: Option<AskedView>,
    /// Where the camera leaves from.
    departure: CameraPlace,
    place: CameraPlace,
    /// Where the step leads, or what it keeps from its start.
    goal: CameraPlace,
    /// Position of the step among those of the path.
    step: usize,
    /// Ticks the step has already lasted.
    ticks: u32,
    is_over: bool,
}

/// Where a camera is, and what it looks at.
#[derive(Debug, Clone, Copy, PartialEq)]
struct CameraPlace {
    eye: Vec3,
    focus: Vec3,
}

impl From<&CameraLook> for CameraPlace {
    fn from(look: &CameraLook) -> Self {
        Self {
            eye: look.eye,
            focus: look.focus,
        }
    }
}

impl CameraPlace {
    fn towards(self, goal: Self, share: f32) -> Self {
        Self {
            eye: self.eye.lerp(goal.eye, share),
            focus: self.focus.lerp(goal.focus, share),
        }
    }
}

impl PathCamera {
    /// A camera that has just left its unit.
    pub fn new(path: CameraPath, asked: Option<AskedView>, sight: &PathSight) -> Self {
        let place = CameraPlace::from(&sight.follow);
        let mut camera = Self {
            path,
            asked,
            departure: place,
            place,
            goal: place,
            step: 0,
            ticks: 0,
            is_over: false,
        };
        camera.advance(sight);
        camera
    }

    /// Goes on for one tick.
    pub fn advance(&mut self, sight: &PathSight) {
        while let Some(step) = self.path.steps.get(self.step).copied() {
            if self.ticks == 0 {
                self.goal = self.goal(&step, sight);
            }
            if !self.follow(&step, sight) {
                break;
            }
            self.ticks += 1;
            if self.ticks < self.length(&step) {
                return;
            }
            self.ticks = 0;
            self.step += 1;
        }
        self.is_over = true;
    }

    /// Goes back to the unit at once, when a player can ask for it.
    pub const fn leave(&mut self) {
        self.is_over |= self.path.can_be_left;
    }

    /// Whether it has shown everything.
    pub const fn is_over(&self) -> bool {
        self.is_over
    }

    /// Whether nothing else is on the screen.
    pub const fn has_bars(&self) -> bool {
        self.path.has_bars && !self.is_over
    }

    /// Whether the battle stands still meanwhile.
    pub fn stops_battle(&self) -> bool {
        !self.is_over && self.asked.is_some_and(|asked| asked.stops)
    }

    /// The units that wait for its end.
    pub fn awaited(&self) -> AwaitedUnits {
        if self.is_over {
            AwaitedUnits::Nobody
        } else {
            self.path.awaits
        }
    }

    /// Where it is.
    pub fn look(&self) -> CameraLook {
        CameraLook::new(self.place.eye, self.place.focus)
    }

    fn length(&self, step: &PathStep) -> u32 {
        let asked = || self.asked.map_or(0, |asked| asked.ticks);
        step.ticks.unwrap_or_else(asked)
    }

    /// Where a step that starts now leads.
    fn goal(&self, step: &PathStep, sight: &PathSight) -> CameraPlace {
        let here = self.place;
        match step.way {
            PathWay::Approach {} => {
                let way = (here.eye - here.focus).normalize_or_zero();
                let distance = self.asked.map_or(0.0, |asked| asked.distance);
                CameraPlace {
                    eye: here.focus + way * distance,
                    ..here
                }
            }
            PathWay::GoBack {} => self.departure,
            PathWay::Rejoin {} => CameraPlace::from(&sight.follow),
            PathWay::Front(view) => {
                let subject = sight.subject(view.subject, self.asked.as_ref());
                let height = subject.map_or(0.0, |subject| looked_height(&view, &subject));
                CameraPlace {
                    eye: Vec3::Y * height.max(view.eye_height),
                    ..here
                }
            }
            PathWay::Stay {} | PathWay::Turn { .. } | PathWay::Around(_) => here,
        }
    }

    /// Does a step for one tick, and tells whether what it shows is still there.
    fn follow(&mut self, step: &PathStep, sight: &PathSight) -> bool {
        let asked = self.asked;
        let subject = |subject| sight.subject(subject, asked.as_ref());
        let left = self.length(step).saturating_sub(self.ticks);
        let share = (left.max(1) as f32).recip();
        match step.way {
            PathWay::Stay {} => {}
            PathWay::Turn { subject: shown } => {
                let Some(shown) = subject(shown) else {
                    return false;
                };
                self.place.focus = self.place.focus.lerp(shown.point, share);
            }
            PathWay::Approach {} | PathWay::GoBack {} | PathWay::Rejoin {} => {
                self.place = self.place.towards(self.goal, share);
            }
            PathWay::Front(view) => {
                let Some(shown) = subject(view.subject) else {
                    return false;
                };
                self.place = in_front(&view, &shown, self.goal.eye.y);
            }
            PathWay::Around(view) => {
                let Some(shown) = subject(view.subject) else {
                    return false;
                };
                self.place = around(&view, &shown, sight.pitch, self.ticks);
            }
        }
        // What the plan has asked to show can go away at any time.
        self.asked.is_none() || subject(PathSubject::Asked).is_some()
    }
}

/// Height at which a camera in front of something looks at it.
fn looked_height(view: &FrontView, subject: &SeenSubject) -> f32 {
    (view.height * subject.end.height * subject.size).max(view.least_height)
}

fn in_front(view: &FrontView, subject: &SeenSubject, eye_height: f32) -> CameraPlace {
    let distance = subject.end.end_distance * (view.first_distance + view.distance * subject.size);
    let way = subject.facing.vector() * distance.max(view.least_distance);
    CameraPlace {
        eye: subject.position + way + Vec3::Y * eye_height,
        focus: subject.position + Vec3::Y * looked_height(view, subject),
    }
}

/// The place of a camera that has been turning around something for some ticks, `pitch` being its angle above it.
fn around(view: &AroundView, subject: &SeenSubject, pitch: f32, ticks: u32) -> CameraPlace {
    let turn = view.turn + view.turn_speed * ticks as f32;
    let heading: Heading = subject.facing.turned(turn);
    let way = Quat::from_rotation_y(heading.degrees().to_radians())
        * Quat::from_rotation_x(-pitch.to_radians())
        * Vec3::Z;
    let height = (subject.camera.height + view.height) * subject.height_share;
    let focus = subject.position + Vec3::Y * height;
    CameraPlace {
        eye: focus + way * subject.camera.maximum_distance * view.distance,
        focus,
    }
}

#[cfg(test)]
mod tests {
    use capsule_content::definition::borg::{BorgCamera, EndView};
    use capsule_simulation::unit::UnitId;

    use super::*;

    const ASKED: AskedView = AskedView {
        unit: UnitId::new(3),
        joint: 3,
        distance: 100.0,
        ticks: 7,
        stops: true,
    };
    const SHOWN: Vec3 = Vec3::new(500.0, 40.0, 900.0);

    fn subject(size: f32) -> SeenSubject {
        SeenSubject {
            point: SHOWN,
            position: Vec3::ZERO,
            facing: Heading::from_degrees(90.0),
            size,
            camera: BorgCamera {
                height: 50.0,
                minimum_distance: 200.0,
                maximum_distance: 300.0,
                lowest_target: 5.0,
                highest_target: 12.0,
                end: EndView::default(),
            },
            height_share: 1.0,
            end: EndView {
                height: 80.0,
                end_distance: 200.0,
                ..EndView::default()
            },
        }
    }

    fn sight(eye: Vec3, shown: Option<SeenSubject>) -> PathSight<'static> {
        PathSight {
            follow: CameraLook::new(eye, Vec3::ZERO),
            pitch: 0.0,
            find: Box::new(move |_, _| shown),
        }
    }

    fn step(ticks: u32, way: PathWay) -> PathStep {
        PathStep {
            ticks: Some(ticks),
            way,
        }
    }

    fn watch() -> CameraPath {
        CameraPath {
            awaits: AwaitedUnits::Everyone,
            has_bars: true,
            can_be_left: false,
            steps: vec![
                step(30, PathWay::Stay {}),
                step(
                    10,
                    PathWay::Turn {
                        subject: PathSubject::Asked,
                    },
                ),
                step(10, PathWay::Approach {}),
                PathStep {
                    ticks: None,
                    way: PathWay::Stay {},
                },
                step(10, PathWay::GoBack {}),
                step(2, PathWay::Stay {}),
            ],
        }
    }

    #[test]
    fn a_camera_comes_near_then_goes_back() {
        let start = Vec3::new(0.0, 50.0, -300.0);
        let sight = sight(start, Some(subject(1.0)));
        let mut camera = PathCamera::new(watch(), Some(ASKED), &sight);
        let mut ticks = 1;
        let mut nearest = f32::MAX;
        while !camera.is_over() {
            assert!(camera.has_bars() && camera.stops_battle());
            camera.advance(&sight);
            ticks += 1;
            nearest = nearest.min(camera.look().eye.distance(SHOWN));
        }
        // A step that ends shares its last tick with the next one.
        assert_eq!(ticks, 30 + 10 + 10 + 7 + 10 + 2 - 5);
        assert!((nearest - ASKED.distance).abs() < 0.1, "{nearest}");
        assert!(camera.look().eye.distance(start) < 0.01, "{camera:?}");
        assert!(!camera.has_bars() && camera.awaited() == AwaitedUnits::Nobody);
    }

    #[test]
    fn a_camera_leaves_what_is_not_there_any_more() {
        let mut camera = PathCamera::new(watch(), Some(ASKED), &sight(Vec3::Z, Some(subject(1.0))));
        assert!(!camera.is_over());
        camera.leave();
        assert!(!camera.is_over());
        camera.advance(&sight(Vec3::Z, None));
        assert!(camera.is_over());
    }

    #[test]
    fn a_camera_in_front_of_what_grows_goes_away_from_it() {
        let view = FrontView {
            subject: PathSubject::Own,
            height: 0.5,
            least_height: 4.0,
            eye_height: 5.0,
            first_distance: 0.1,
            distance: 1.0,
            least_distance: 30.0,
        };
        let path = CameraPath {
            can_be_left: true,
            steps: vec![step(3, PathWay::Front(view)), step(2, PathWay::Rejoin {})],
            ..CameraPath::default()
        };
        let behind = Vec3::new(-300.0, 60.0, 0.0);
        let mut camera = PathCamera::new(path, None, &sight(behind, Some(subject(0.0))));
        let first = camera.look();
        assert!(first.eye.distance(Vec3::new(30.0, 5.0, 0.0)) < 0.01, "{first:?}");
        assert_eq!(first.focus, Vec3::Y * 4.0);
        camera.advance(&sight(behind, Some(subject(1.0))));
        let last = camera.look();
        assert!(last.eye.distance(Vec3::new(220.0, 5.0, 0.0)) < 0.01, "{last:?}");
        assert_eq!(last.focus, Vec3::Y * 40.0);
        camera.leave();
        assert!(camera.is_over());
    }

    #[test]
    fn a_camera_turns_around_what_it_shows() {
        let view = AroundView {
            subject: PathSubject::Marked,
            height: 10.0,
            distance: 0.5,
            turn: 90.0,
            turn_speed: 45.0,
        };
        let path = CameraPath {
            steps: vec![step(5, PathWay::Around(view))],
            ..CameraPath::default()
        };
        let sight = sight(Vec3::Z, Some(subject(1.0)));
        let mut camera = PathCamera::new(path, None, &sight);
        let focus = Vec3::Y * 60.0;
        assert!(
            camera.look().eye.distance(focus - Vec3::Z * 150.0) < 0.01,
            "{camera:?}"
        );
        camera.advance(&sight);
        camera.advance(&sight);
        assert!(
            camera.look().eye.distance(focus - Vec3::X * 150.0) < 0.01,
            "{camera:?}"
        );
    }
}
