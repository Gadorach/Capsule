use capsule_content::definition::{CameraPath, PathSubject};
use capsule_model::scene::ScreenPart;
use capsule_simulation::angle::Heading;
use capsule_simulation::battle::{Battle, BattleEvent, BattleUnit};
use capsule_simulation::unit::{ArrivalState, CameraRequest, UnitId};
use fastrand::Rng;
use glam::{Quat, Vec3};

use super::SeatControl;
use crate::battle::camera::{
    AimedPoint, AskedView, CameraLook, CameraOrder, CameraRig, FollowCamera, PathCamera, PathSight,
    ShotCamera, ShownAct, ShownBody, ShownTarget,
};

/// A view of a battle.
#[derive(Debug, Clone)]
pub struct BattleSeat {
    /// The unit the view belongs to.
    pub unit: UnitId,
    /// Who plays that unit.
    pub control: SeatControl,
    /// Position of the view among those that share the screen.
    pub view: usize,
    /// Part of the screen the view takes, or nothing when another computer shows it.
    pub part: Option<ScreenPart>,
    /// The unit the camera follows, another one once the one of the view is out of the battle.
    pub shown: UnitId,
    /// The camera.
    pub camera: FollowCamera,
    /// The camera that shows for a moment what the unit does.
    pub shot: Option<ShotCamera>,
    /// The camera that shows something else for a while.
    pub path: Option<PathCamera>,
}

impl BattleSeat {
    /// Follows the battle for one tick, `shown` being the unit to look at.
    pub fn advance(&mut self, battle: &Battle, rig: &CameraRig, shown: UnitId) {
        let Some(unit) = battle.unit(shown) else {
            return;
        };
        let events = battle.events();
        // The camera stays with a borg that comes where the previous one was.
        let comes_from_elsewhere = events.contains(&BattleEvent::Arrived { unit: shown })
            && !events.contains(&BattleEvent::Relieved { unit: shown });
        if comes_from_elsewhere || shown != self.shown {
            self.camera = rig.behind(unit);
            self.shot = None;
        }
        self.shown = shown;
        let state = unit.state();
        let body = &unit.profile().borg.body;
        let order = CameraOrder {
            borg: rig.around(unit),
            position: state.feet(),
            height: body.height * state.size,
            target: state.target.map(|target| AimedPoint {
                unit: target.unit.index(),
                point: target.point,
            }),
            is_swift: state.stands_on_unit() || rig.definition.swift.is_for(&state.body.role),
            held_after: rig.definition.held.ticks_after(
                state.conditions.keys().map(|name| name.as_str()),
                state.body.is_hidden.then_some(state.body.role.as_str()),
            ),
        };
        self.camera.advance(&order);
    }

    /// Shows for a moment what the unit does, when it asks for it.
    pub fn show_act(&mut self, battle: &Battle, rig: &CameraRig, chance: &mut Rng) {
        let Some(act) = self.act(battle, rig) else {
            return;
        };
        self.shot.take_if(|shot| !shot.advance(&act));
        for event in battle.events() {
            let BattleEvent::CameraAsked { unit, request } = event else {
                continue;
            };
            if *unit != self.shown {
                continue;
            }
            let CameraRequest::Shots { cue, restarts } = request else {
                self.shot = None;
                continue;
            };
            let is_shown = self.shot.as_ref().is_some_and(|shot| shot.comes_from(&cue.shots));
            if (*restarts || !is_shown)
                && let Some(shots) = rig.shots.get(&cue.shots)
            {
                self.shot = ShotCamera::new(&rig.definition.shots, shots, cue, &act, chance);
            }
        }
    }

    /// Shows how the first borg of the view becomes a giant, when it does and there is a way to.
    pub fn open(&mut self, battle: &Battle, rig: &CameraRig, opening: Option<&CameraPath>) {
        let arrival = battle
            .unit(self.unit)
            .and_then(|unit| unit.state().arrival.as_ref());
        let path = opening.filter(|_| arrival.is_some_and(ArrivalState::is_giant));
        self.path = path.map(|path| PathCamera::new(path.clone(), None, &self.sight(battle, rig)));
    }

    /// Goes on showing something else, or starts to when the plan of the battle asks for it.
    pub fn follow_path(&mut self, battle: &Battle, rig: &CameraRig) {
        let is_asked = self.control != SeatControl::Nobody && battle.outcome().is_none();
        if let Some(asked) = asked_view(battle).filter(|_| is_asked) {
            let watch = rig.definition.watch.clone();
            self.path = Some(PathCamera::new(watch, Some(asked), &self.sight(battle, rig)));
        } else if let Some(mut path) = self.path.take_if(|path| !path.is_over()) {
            path.advance(&self.sight(battle, rig));
            self.path = Some(path);
        } else {
            self.path = None;
        }
    }

    /// What a camera that shows something else knows of the battle.
    fn sight<'a>(&self, battle: &'a Battle, rig: &'a CameraRig) -> PathSight<'a> {
        let own = self.unit;
        PathSight {
            follow: self.usual_look(),
            pitch: rig.definition.pitch,
            find: Box::new(move |subject, asked| {
                let (unit, joint) = match subject {
                    PathSubject::Own => (own, None),
                    PathSubject::Marked => (battle.units().find(|(id, _)| battle.is_marked(*id))?.0, None),
                    PathSubject::Asked => asked.map(|asked| (asked.unit, Some(asked.joint)))?,
                };
                let unit = battle.unit(unit).filter(|unit| !unit.state().is_gone)?;
                Some(rig.subject(unit, joint))
            }),
        }
    }

    /// Whether the camera shows what the unit does instead of following it.
    pub fn shows_act(&self) -> bool {
        self.shot.as_ref().is_some_and(|shot| shot.look().is_some())
    }

    /// Whether the player cannot change the target, which the view is not ready to show.
    pub fn keeps_target(&self) -> bool {
        self.shows_act() || self.camera.is_turning()
    }

    /// Direction the player looks at.
    pub fn heading(&self) -> Heading {
        let shot = self.shot.as_ref().and_then(ShotCamera::heading);
        shot.unwrap_or_else(|| self.camera.heading())
    }

    /// Where the camera is.
    pub fn look(&self) -> CameraLook {
        let path = self.path.as_ref().map(PathCamera::look);
        path.unwrap_or_else(|| self.usual_look())
    }

    /// Where the camera is when nothing else than the unit is shown.
    fn usual_look(&self) -> CameraLook {
        let shot = self.shot.as_ref().and_then(ShotCamera::look);
        shot.unwrap_or_else(|| CameraLook::new(self.camera.eye(), self.camera.focus()))
    }

    /// What a camera can show of the unit.
    fn act<'a>(&self, battle: &'a Battle, rig: &CameraRig) -> Option<ShownAct<'a>> {
        let body = |unit: &BattleUnit| {
            let body = &unit.profile().borg.body;
            ShownBody {
                position: unit.state().position,
                height: body.height * unit.state().size,
                width: body.width * unit.state().size,
            }
        };
        let unit = battle.unit(self.shown)?;
        let state = unit.state();
        let target = state.target.and_then(|target| {
            Some(ShownTarget {
                body: body(battle.unit(target.unit)?),
                point: target.point,
            })
        });
        let front = Quat::from_rotation_x(-state.pitch.to_radians()) * Vec3::Z;
        Some(ShownAct {
            unit: body(unit),
            front: Quat::from_rotation_y(state.facing.degrees().to_radians()) * front,
            size: state.size,
            target,
            stances: [
                state.body.stance.as_str(),
                state.upper.as_ref().map_or("", |upper| upper.stance.as_str()),
            ],
            is_meeting: state.partner.is_some() && !state.fuses,
            has_touched: state.has_just_touched(),
            field_of_view: rig.definition.field_of_view,
        })
    }
}

/// What the plan of a battle has just asked the cameras to show.
fn asked_view(battle: &Battle) -> Option<AskedView> {
    battle.events().iter().find_map(|event| {
        let BattleEvent::Watched {
            borg,
            joint,
            distance,
            ticks,
            stops,
        } = event
        else {
            return None;
        };
        let (unit, _) = battle.units().find(|(_, unit)| {
            unit.profile().id == *borg && unit.spawn().mind.is_some() && !unit.state().is_gone
        })?;
        Some(AskedView {
            unit,
            joint: usize::try_from(*joint).ok()?,
            distance: *distance,
            ticks: *ticks,
            stops: *stops,
        })
    })
}
