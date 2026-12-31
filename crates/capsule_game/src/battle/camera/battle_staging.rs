use capsule_content::definition::EndDefinition;
use capsule_screen::battle::BattleShot;
use capsule_simulation::battle::{Battle, BattleOutcome, BattleUnit, LastBlow};
use capsule_simulation::unit::UnitId;
use fastrand::Rng;

use super::{
    BlowCamera, CameraLook, CameraRig, OrbitCamera, OrbitOrder, RovingCamera, RovingScene, RovingSubject,
    ShownUnit,
};

/// Stances of a unit that something hits or that lies on the ground.
const HURT_STANCES: [&str; 2] = ["hurt", "down"];

/// The cameras a screen has put in place of those of the players.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum BattleStaging {
    /// None: each player keeps his own.
    #[default]
    Players,
    /// One for the whole screen, that shows what has ended the battle.
    Blow {
        /// The camera.
        camera: Box<BlowCamera>,
        /// What it shows.
        blow: LastBlow,
    },
    /// One around the unit of each view.
    Units(Vec<OrbitCamera>),
    /// One for the whole screen, that goes from unit to unit.
    Roving(Box<RovingCamera>),
}

/// The battle a staging shows, and the views of its players.
#[derive(Debug)]
pub struct StagedBattle<'a> {
    /// The battle.
    pub battle: &'a Battle,
    /// How the cameras move.
    pub rig: &'a CameraRig,
    /// The unit of each view, in order.
    pub units: Vec<UnitId>,
}

impl BattleStaging {
    /// Shows something, going on when it is already shown.
    ///
    /// The last unit of a battle that no blow has ended is the one of the first view.
    pub fn show(&mut self, shot: BattleShot, staged: &StagedBattle, chance: &mut Rng) {
        match shot {
            BattleShot::Players => *self = Self::Players,
            BattleShot::Blow => {
                if !matches!(self, Self::Blow { .. }) {
                    *self = staged.blow_camera().unwrap_or_default();
                }
            }
            BattleShot::Striker => {
                if !matches!(self, Self::Blow { .. }) {
                    *self = staged.blow_camera().unwrap_or_default();
                }
                if let Self::Blow { camera, blow } = self
                    && let Some(striker) = staged.shown(blow.striker.unwrap_or(blow.victim))
                {
                    camera.leave_victim(&striker);
                }
            }
            BattleShot::Units => {
                if !matches!(self, Self::Units(_)) {
                    let units = staged.units.iter();
                    let cameras = units.filter_map(|unit| staged.orbit_camera(*unit, chance.bool()));
                    *self = Self::Units(cameras.collect());
                }
            }
            BattleShot::Roving => {
                if !matches!(self, Self::Roving(_)) {
                    let definition = staged.rig.definition.roving.clone();
                    *self = Self::Roving(Box::new(RovingCamera::new(definition)));
                }
            }
        }
    }

    /// Moves the cameras for one tick.
    pub fn advance(&mut self, staged: &StagedBattle, chance: &mut Rng) {
        match self {
            Self::Players => {}
            Self::Blow { camera, blow } => {
                let striker = blow.striker.unwrap_or(blow.victim);
                if let (Some(victim), Some(striker)) = (staged.shown(blow.victim), staged.shown(striker)) {
                    camera.advance(&victim, &striker, staged.battle.arena());
                }
            }
            Self::Units(cameras) => {
                for (camera, unit) in cameras.iter_mut().zip(&staged.units) {
                    if let Some(unit) = staged.battle.unit(*unit) {
                        camera.advance(unit.state().position, unit.state().facing);
                    }
                }
            }
            Self::Roving(camera) => camera.advance(&staged.roving_scene(), chance),
        }
    }

    /// Whether there is only one view, on the whole screen.
    pub const fn is_whole(&self) -> bool {
        matches!(self, Self::Blow { .. } | Self::Roving(_))
    }

    /// Whether nobody plays what the cameras show.
    pub const fn is_unplayed(&self) -> bool {
        matches!(self, Self::Roving(_))
    }

    /// Where the cameras are, or nothing when they are the ones of the players.
    pub fn looks(&self) -> Option<Vec<CameraLook>> {
        match self {
            Self::Players => None,
            Self::Blow { camera, .. } => Some(vec![camera.look()]),
            Self::Units(cameras) => Some(cameras.iter().map(OrbitCamera::look).collect()),
            Self::Roving(camera) => camera.look().map(|look| vec![look]),
        }
    }
}

impl StagedBattle<'_> {
    const fn end(&self) -> &EndDefinition {
        &self.rig.definition.end
    }

    fn shown(&self, unit: UnitId) -> Option<ShownUnit> {
        let unit = self.battle.unit(unit)?;
        let borg = &unit.profile().borg;
        Some(ShownUnit {
            position: unit.state().position,
            facing: unit.state().facing,
            height: borg.body.height * borg.body.scale,
            focus_height: borg.camera.height,
            nearest: borg.camera.minimum_distance,
        })
    }

    fn roving_scene(&self) -> RovingScene<'_> {
        let units: Vec<_> = self.battle.units().collect();
        let place_of = |unit: UnitId| units.iter().position(|(id, _)| *id == unit);
        let subjects = units.iter().map(|(_, unit)| {
            let state = unit.state();
            let body = &unit.profile().borg.body;
            let target = state.target.as_ref();
            RovingSubject {
                position: state.position,
                centre: unit.target_point(),
                facing: state.facing,
                height: body.height * body.scale,
                camera: unit.profile().borg.camera,
                size: 1.0 + (state.shown_size() - 1.0) * self.rig.definition.size_share,
                target: target.and_then(|target| Some((place_of(target.as_unit()?)?, target.point))),
                is_there: BattleUnit::is_fighting(unit),
                is_free: state.arrival.is_none() && !state.is_carried,
                is_hurt: HURT_STANCES.contains(&state.body.stance.as_str()),
            }
        });
        RovingScene {
            arena: self.battle.arena(),
            subjects: subjects.collect(),
        }
    }

    fn blow_camera(&self) -> Option<BattleStaging> {
        let alone = || {
            self.units.first().map(|unit| LastBlow {
                victim: *unit,
                striker: None,
            })
        };
        let blow = self.battle.last_blow().or_else(alone)?;
        let victim = self.shown(blow.victim)?;
        let striker = blow.striker.and_then(|striker| self.shown(striker));
        Some(BattleStaging::Blow {
            camera: Box::new(BlowCamera::new(*self.end(), &victim, &striker.unwrap_or(victim))),
            blow,
        })
    }

    fn orbit_camera(&self, unit: UnitId, shows_second_side: bool) -> Option<OrbitCamera> {
        let unit = self.battle.unit(unit)?;
        let has_won = self.battle.outcome() == Some(BattleOutcome::Won(unit.state().team));
        let end = self.end();
        let order = OrbitOrder {
            definition: match (has_won, BattleUnit::is_fighting(unit)) {
                (true, _) => end.winner,
                (false, true) => end.loser,
                (false, false) => end.absent,
            },
            view: unit.profile().borg.camera.end,
            zoom: self.rig.layout.distance,
            shows_second_side,
        };
        Some(OrbitCamera::new(
            order,
            unit.state().position,
            unit.state().facing,
        ))
    }
}
