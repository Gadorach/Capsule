use capsule_content::definition::borg::sequence::CameraCue;
use capsule_content::definition::common::DefinitionId;
use capsule_content::definition::{CameraShot, CameraShots, ShotFrame, ShotRules};
use capsule_simulation::angle::Heading;
use fastrand::Rng;
use glam::{Quat, Vec2, Vec3};

use super::CameraLook;

/// A camera that shows for a moment what a unit does.
#[derive(Debug, Clone, PartialEq)]
pub struct ShotCamera {
    rules: ShotRules,
    /// The ways to show it that this one has been drawn from.
    shots: DefinitionId,
    shot: CameraShot,
    end: ShotEnd,
    ticks_left: u32,
    /// What it shows, once it has something to show.
    framing: Option<Framing>,
}

/// What a camera shows of an act of a unit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShownAct<'a> {
    /// The unit.
    pub unit: ShownBody,
    /// Direction the front of its body looks at.
    pub front: Vec3,
    /// Size of its model, 1 being the usual one.
    pub size: f32,
    /// The unit it aims at.
    pub target: Option<ShownTarget>,
    /// Stances of what its whole body and its upper body do, the second one being empty when they do the same.
    pub stances: [&'a str; 2],
    /// Whether it is on its way to become one with another unit.
    pub is_meeting: bool,
    /// Whether it has just touched something.
    pub has_touched: bool,
    /// Vertical field of view of the camera, in degrees.
    pub field_of_view: f32,
}

/// A body a camera shows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShownBody {
    /// Where its feet are.
    pub position: Vec3,
    /// Its height.
    pub height: f32,
    /// Its width.
    pub width: f32,
}

/// What a unit aims at, as a camera shows it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShownTarget {
    /// Its body.
    pub body: ShownBody,
    /// The point the unit aims at.
    pub point: Vec3,
}

/// What ends a shot before its time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ShotEnd {
    /// The unit leaves a group of stances.
    Stance(usize),
    /// The unit has become one with another one, or has given up.
    Meeting,
    /// Nothing.
    Time,
}

/// Where the camera is.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Framing {
    /// Direction from what it looks at to the camera, without the angle above it.
    way: Vec3,
    distance: f32,
    /// What the distance gains each tick.
    drift: f32,
    nearest: f32,
    eye: Vec3,
    focus: Vec3,
}

impl ShownAct<'_> {
    /// Whether what it does has one of some stances.
    fn is_in(&self, stances: &[String]) -> bool {
        stances
            .iter()
            .any(|stance| self.stances.contains(&stance.as_str()))
    }
}

impl ShotCamera {
    /// Draws one of the shots an act asks for, or nothing when there is nothing to show.
    pub fn new(
        rules: &ShotRules,
        shots: &CameraShots,
        cue: &CameraCue,
        act: &ShownAct,
        chance: &mut Rng,
    ) -> Option<Self> {
        let mut shot = *chance.choice(&shots.shots)?;
        if act.target.is_none() && shot.frame != ShotFrame::Unit {
            return None;
        }
        if chance.bool() {
            shot.start = -shot.start;
            shot.turn = -shot.turn;
        }
        let end = match rules.stances.iter().position(|group| act.is_in(group)) {
            Some(group) => ShotEnd::Stance(group),
            None if act.is_meeting => ShotEnd::Meeting,
            None => ShotEnd::Time,
        };
        let ticks = cue.ticks.unwrap_or(shot.ticks);
        Some(Self {
            rules: rules.clone(),
            shots: cue.shots.clone(),
            shot,
            end,
            ticks_left: ticks.saturating_sub(1),
            framing: None,
        })
    }

    /// Whether it has been drawn from some shots.
    pub fn comes_from(&self, shots: &DefinitionId) -> bool {
        self.shots == *shots
    }

    /// Follows the act for one tick, and gives whether it goes on.
    pub fn advance(&mut self, act: &ShownAct) -> bool {
        let is_seen = match self.framing {
            Some(framing) => {
                let framing = self.followed(framing, act);
                self.framing = Some(framing);
                self.sees(&framing, act)
            }
            None => {
                self.framing = self.framed(act);
                true
            }
        };
        self.ticks_left = self.ticks_left.saturating_sub(1);
        is_seen && (self.shot.outlasts || self.ticks_left > 0 && self.is_followed(act))
    }

    /// Where the camera is, once it has something to show.
    pub fn look(&self) -> Option<CameraLook> {
        self.framing
            .map(|framing| CameraLook::new(framing.eye, framing.focus))
    }

    /// Direction the player looks at, when the stick follows this camera.
    pub fn heading(&self) -> Option<Heading> {
        let framing = self.framing.filter(|_| self.shot.steers)?;
        let way = framing.focus - framing.eye;
        Some(Heading::of(Vec2::new(way.x, way.z)))
    }

    /// Whether the unit still does what the camera shows.
    fn is_followed(&self, act: &ShownAct) -> bool {
        match self.end {
            ShotEnd::Stance(group) => act.is_in(&self.rules.stances[group]),
            ShotEnd::Meeting => act.is_meeting,
            ShotEnd::Time => true,
        }
    }

    /// Whether what the unit does can be shown.
    fn is_ready(&self, act: &ShownAct) -> bool {
        if self.shot.frame != ShotFrame::Both {
            return true;
        }
        if self.shot.waits_for_touch {
            return act.has_touched;
        }
        act.target.is_some_and(|target| {
            target.point.distance(act.unit.position) <= act.unit.width * self.rules.reach
        })
    }

    /// The first place of the camera, unless what the unit does cannot be shown yet.
    fn framed(&self, act: &ShownAct) -> Option<Framing> {
        if !self.is_ready(act) {
            return None;
        }
        let rules = &self.rules;
        let far_enough = |size: f32| size * rules.margin / rules.view_size;
        let whole_height = far_enough(act.unit.height) * 2.0;
        let whole = match (self.shot.frame, act.target) {
            (ShotFrame::Both, Some(target)) => {
                let between = (target.body.position - act.unit.position).with_y(0.0).length();
                let widths = f32::midpoint(act.unit.width, target.body.width);
                far_enough(widths) + between / rules.view_size
            }
            _ => far_enough(act.unit.width) * 2.0,
        };
        // A giant is shown from nearer than its size asks for.
        let nearness = 1.0 + (act.size - 1.0) * rules.giant_nearness;
        let nearest = whole_height * rules.nearest / nearness;
        let distance = (whole.max(whole_height) / nearness * self.shot.distance).max(nearest);
        let framing = Framing {
            way: Quat::from_rotation_y(self.shot.start.to_radians()) * self.first_way(act),
            distance,
            drift: distance * self.shot.drift,
            nearest,
            eye: Vec3::ZERO,
            focus: Vec3::ZERO,
        };
        let focus = self.focus(act).unwrap_or(act.unit.position);
        Some(Framing {
            eye: focus + self.offset(&framing),
            focus,
            distance: (distance + framing.drift).max(nearest),
            ..framing
        })
    }

    /// The next place of the camera.
    fn followed(&self, before: Framing, act: &ShownAct) -> Framing {
        let framing = Framing {
            way: Quat::from_rotation_y(self.shot.turn.to_radians()) * before.way,
            ..before
        };
        let focus = self.focus(act).unwrap_or(before.focus);
        let place = focus + self.offset(&framing);
        Framing {
            eye: before.eye.lerp(place, self.rules.follow),
            focus,
            distance: (before.distance + before.drift).max(before.nearest),
            ..framing
        }
    }

    /// Direction the side of the camera is counted from.
    fn first_way(&self, act: &ShownAct) -> Vec3 {
        let target = act.target.filter(|_| self.shot.frame == ShotFrame::Both);
        let way = target.map(|target| (target.point - act.unit.position).with_y(0.0));
        way.and_then(Vec3::try_normalize).unwrap_or(act.front)
    }

    /// The point the camera looks at, unless there is nothing to look at any more.
    fn focus(&self, act: &ShownAct) -> Option<Vec3> {
        let middle = |body: &ShownBody| body.position + Vec3::Y * body.height * self.rules.focus_height;
        let unit = middle(&act.unit);
        match self.shot.frame {
            ShotFrame::Unit => Some(unit),
            ShotFrame::Target => act.target.map(|target| middle(&target.body)),
            ShotFrame::Both => act
                .target
                .map(|target| unit.midpoint(target.point).with_y(unit.y)),
        }
    }

    /// The way from the point the camera looks at to its place.
    fn offset(&self, framing: &Framing) -> Vec3 {
        let rise = framing.way.length() * self.shot.pitch.to_radians().tan();
        (framing.way + Vec3::Y * rise).normalize_or_zero() * framing.distance
    }

    /// Whether what the camera shows is still in its view.
    fn sees(&self, framing: &Framing, act: &ShownAct) -> bool {
        let at_height = |place: Vec3| place.with_y(framing.focus.y);
        let unit = at_height(act.unit.position);
        let seen = |place| self.is_in_view(framing, place, act.field_of_view);
        match (self.shot.frame, act.target) {
            (ShotFrame::Unit, _) => seen(unit),
            (ShotFrame::Both, Some(target)) => seen(unit) && seen(at_height(target.point)),
            (ShotFrame::Target, Some(target)) => seen(target.point),
            (_, None) => false,
        }
    }

    fn is_in_view(&self, framing: &Framing, place: Vec3, field_of_view: f32) -> bool {
        let forward = (framing.focus - framing.eye).normalize_or_zero();
        let right = forward.cross(Vec3::Y).normalize_or_zero();
        let up = right.cross(forward);
        let way = place - framing.eye;
        let depth = way.dot(forward);
        let half_height = depth * (field_of_view.to_radians() / 2.0).tan();
        depth > 0.0
            && way.dot(up).abs() <= half_height
            && way.dot(right).abs() <= half_height * self.rules.aspect
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const UNIT: ShownBody = ShownBody {
        position: Vec3::ZERO,
        height: 50.0,
        width: 20.0,
    };

    fn rules() -> ShotRules {
        ShotRules {
            focus_height: 0.5,
            margin: 1.5,
            view_size: 0.75,
            aspect: 1.5,
            nearest: 0.5,
            reach: 10.0,
            follow: 0.2,
            giant_nearness: 0.5,
            stances: vec![vec!["striking".to_owned(), "shooting".to_owned()]],
        }
    }

    fn shots(frame: ShotFrame) -> CameraShots {
        CameraShots {
            shots: vec![CameraShot {
                frame,
                ticks: 30,
                waits_for_touch: false,
                outlasts: false,
                steers: false,
                pitch: 0.0,
                start: 90.0,
                turn: 0.0,
                distance: 1.0,
                drift: 0.0,
            }],
        }
    }

    fn act(target: Option<Vec3>) -> ShownAct<'static> {
        ShownAct {
            unit: UNIT,
            front: Vec3::Z,
            size: 1.0,
            target: target.map(|position| ShownTarget {
                body: ShownBody { position, ..UNIT },
                point: position,
            }),
            stances: ["striking", ""],
            is_meeting: false,
            has_touched: false,
            field_of_view: 41.0,
        }
    }

    fn camera(shots: &CameraShots, act: &ShownAct) -> Option<ShotCamera> {
        let cue = CameraCue {
            shots: "duel".parse().expect("a valid identifier"),
            ticks: None,
        };
        ShotCamera::new(&rules(), shots, &cue, act, &mut Rng::with_seed(1))
    }

    #[test]
    fn it_shows_a_unit_from_its_side() {
        let act = act(None);
        let mut camera = camera(&shots(ShotFrame::Unit), &act).expect("a shot");
        assert_eq!(camera.look(), None);
        assert!(camera.advance(&act));
        let look = camera.look().expect("a place");
        assert_eq!(look.focus, Vec3::Y * 25.0);
        assert!(
            (look.eye.x.abs() - 200.0).abs() < 0.01 && look.eye.z.abs() < 0.01,
            "{look:?}"
        );
    }

    #[test]
    fn it_waits_for_the_target_to_be_near() {
        let (far, near) = (act(Some(Vec3::Z * 300.0)), act(Some(Vec3::Z * 100.0)));
        let mut camera = camera(&shots(ShotFrame::Both), &far).expect("a shot");
        assert!(camera.advance(&far) && camera.look().is_none());
        assert!(camera.advance(&near));
        assert_eq!(camera.look().expect("a place").focus, Vec3::new(0.0, 25.0, 50.0));
    }

    #[test]
    fn nothing_shows_a_target_that_is_not_there() {
        assert_eq!(camera(&shots(ShotFrame::Target), &act(None)), None);
    }

    #[test]
    fn it_ends_with_the_act_or_with_its_time() {
        let act = act(None);
        let mut camera = camera(&shots(ShotFrame::Unit), &act).expect("a shot");
        let mut other = camera.clone();
        let shooting = ShownAct {
            stances: ["running", "shooting"],
            ..act
        };
        assert!(other.advance(&act) && other.advance(&shooting));
        assert!(!other.advance(&ShownAct {
            stances: ["standing", ""],
            ..act
        }));
        let ticks = (0..60).take_while(|_| camera.advance(&act)).count();
        assert_eq!(ticks, 28);
    }
}
