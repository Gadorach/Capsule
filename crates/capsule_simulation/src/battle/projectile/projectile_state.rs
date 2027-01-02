use std::collections::BTreeMap;
use std::sync::Arc;

use capsule_content::definition::borg::combat::{ProjectileDefinition, SwingShell};
use capsule_content::definition::common::DefinitionId;
use capsule_model::trail::TrailPlaces;
use glam::{Affine3A, Mat3, Quat, Vec3};
use rhai::{Dynamic, INT, ImmutableString, Map};

use super::alteration::Alteration;
use super::beam_shape::BeamShape;
use super::behaviour::{CompiledBehaviour, Conduct};
use super::departure::Departure;
use super::lob::Lob;
use super::piece_state::PieceStates;
use super::projectile_look::ProjectileLook;
use super::projectile_phase::ProjectilePhase;
use super::pull::Pull;
use super::ray::Ray;
use super::runners::Runners;
use super::strand::Strand;
use super::surroundings::Dealings;
use super::{Launch, Leaving, Legacy, ProjectileHost, ProjectileSight};
use crate::angle::lob_angle;
use crate::battle::BattleUnit;
use crate::battle::orientation::pointing_with_height;
use crate::luck::Luck;
use crate::unit::{ActiveSwing, Aimable, Ride, Struck, SwingClock, Target, UnitId, UnitProfile, UnitSound};

mod drawing;
mod flight;
mod strikes;

/// Where the values of a projectile are in the borg the scripts see.
const PROJECTILES: &str = "projectiles";
const EXTRA: &str = "extra";

/// Something a unit has shot.
#[derive(Debug, Clone)]
pub struct Projectile {
    /// Name of the projectile in the borg.
    pub name: ImmutableString,
    /// The unit that shot it.
    pub owner: UnitId,
    /// Where it is.
    pub position: Vec3,
    /// Direction it goes in, of length 1.
    pub direction: Vec3,
    /// Ticks since it was shot.
    pub ticks: u32,
    pub(in crate::battle) team: usize,
    pub(in crate::battle) profile: Arc<UnitProfile>,
    pub(in crate::battle) swing: ActiveSwing,
    /// Its number among everything that has been shot.
    pub number: u64,
    /// Hit points left, if it can be destroyed.
    health: Option<f32>,
    /// What it weighs against what touches its solid volumes.
    pub(in crate::battle) weight: f32,
    /// Whether it strikes nothing for now.
    pub(super) is_harmless: bool,
    /// What it stands on, besides the floor.
    pub(in crate::battle) support: Option<Ride>,
    /// How far the walls have just pushed back its solid volumes.
    pub(in crate::battle) wall_push: Vec3,
    /// Whether the unit that shot it is not there any more, or is another borg.
    pub(super) is_abandoned: bool,
    /// Whether its unit gets nothing back once it is over.
    pub(in crate::battle) is_lost: bool,
    /// Whether it cannot strike its unit, nor be struck by what this unit does.
    pub(in crate::battle) spares_owner: bool,
    /// Where it was a tick ago.
    pub previous: Vec3,
    phase: ProjectilePhase,
    /// What it follows.
    pub(in crate::battle) target: Option<Struck>,
    /// Position it goes to, relative to its target.
    target_offset: Vec3,
    /// Where it was shot from.
    origin: Vec3,
    pub(super) speed: f32,
    /// Speed it cannot go beyond, if any.
    maximum_speed: Option<f32>,
    /// What the fields it has gone through make of it.
    alteration: Alteration,
    /// How it falls, if it does.
    lob: Option<Lob>,
    /// The line it strikes along, if it stays on its unit.
    pub(super) ray: Option<Ray>,
    /// Size its unit had when it left.
    scale: f32,
    shape: BeamShape,
    previous_shape: BeamShape,
    /// Direction it went in a tick ago.
    previous_direction: Vec3,
    pub(super) look: ProjectileLook,
    previous_look: ProjectileLook,
    /// How its pieces look besides their definitions.
    pub(super) pieces: PieceStates,
    previous_pieces: PieceStates,
    /// The way of what links it to its unit.
    pub(super) strand: Strand,
    previous_strand: Strand,
    /// Ticks it had when its pieces started.
    shown_from: u32,
    /// Whether its unit goes on aiming at what it holds, or at what it aimed at, as long as it is there.
    pub(in crate::battle) locks_aim: bool,
    /// Whether it stays where it is for now.
    pub(super) is_still: bool,
    /// What it does besides flying.
    pub(super) conduct: Conduct,
    /// Joint of its owner it can come back to, or nothing for its feet.
    pub(super) joint: Option<usize>,
    /// Where that joint is.
    pub(super) home: Affine3A,
    /// Where it was a tick ago.
    previous_home: Affine3A,
    /// Its target, where it is now.
    pub(super) goal: Option<Aimable>,
    /// The first unit it has struck.
    pub(super) host: Option<ProjectileHost>,
    /// Whether nothing can strike it.
    pub(super) is_safe: bool,
    /// Whether the units can aim at it for now, when it has a volume for that.
    pub(super) can_be_aimed_at: bool,
    /// Whether it pulls the other projectiles to it.
    pub(super) is_pulling: bool,
    /// Whether something else that its unit has shot since pulls them instead.
    pub(super) is_replaced: bool,
    /// Speed at which it goes to what pulls it.
    pull_speed: f32,
    /// What it is heard doing.
    pub(super) sounds: Vec<UnitSound>,
    /// What is seen of what it does.
    sights: Vec<ProjectileSight>,
    /// Names of the effects its behaviour has asked for since they were last shown.
    pub(super) effects: Vec<ImmutableString>,
    /// The trails it leaves, in the order of its definition.
    trails: Vec<TrailPlaces>,
    /// What it does with the units around it.
    pub(super) dealings: Dealings,
    /// Whether it has struck something since its last movement.
    pub(super) has_struck: bool,
    /// Where it has touched the first thing it has struck since then.
    pub(super) contact: Option<Vec3>,
    /// Whether something of the stage is among what it has struck since then.
    pub(super) has_struck_obstacle: bool,
    /// Whether something that guards what is behind it has stopped it since then.
    pub(super) has_met_guard: bool,
    /// Whether something has struck it since then.
    pub(super) is_struck: bool,
    /// Whether its unit has shot it again since then.
    pub(super) is_renewed: bool,
    /// Whether its unit has just called what it answers to.
    pub(super) is_called: bool,
    /// Whether something of the stage was in its way in its last movement.
    pub(super) has_met_wall: bool,
    /// Whether its last movement has taken it out of the arena.
    pub(super) is_outside: bool,
    /// Whether it has come to what pulls it since then.
    pub(super) is_swallowed: bool,
    /// Where the line it draws begins, if it draws one.
    pub tail: Option<Vec3>,
    /// Where it began a tick ago.
    previous_tail: Option<Vec3>,
    /// Whether it strikes all along that line.
    pub(super) strikes_along: bool,
    /// What runs along that line.
    runners: Runners,
    /// What it is heard doing where they start.
    runner_sounds: Vec<(UnitSound, Vec3)>,
    /// What it has just left behind.
    pub(super) left: Vec<Leaving>,
    /// Ammunition of its owner it has just taken a shot from.
    pub(super) spent: Vec<ImmutableString>,
    /// Ammunition of its owner it has just given a shot back to.
    pub(super) regained: Vec<ImmutableString>,
    /// Openings of its owner it has just asked for.
    pub(super) opened: Vec<ImmutableString>,
    /// Whether it has just asked to follow what its unit aims at, or nothing more.
    pub(super) wants_target: Option<bool>,
    /// Ticks its unit has asked it to wait for, which only its behaviour reads.
    pub(super) delay: f32,
    /// Values of its definition that only its behaviour reads.
    pub(super) extra: Dynamic,
    /// What the chance of its look starts from.
    seed: u64,
    chance: Luck,
    /// Ticks it had when its swing started.
    swing_start: u32,
}

impl Projectile {
    /// What a unit shoots or what something it has shot leaves behind, if the borg has a projectile with that name.
    pub(in crate::battle) fn new(
        launch: Launch,
        behaviours: &BTreeMap<DefinitionId, Arc<CompiledBehaviour>>,
    ) -> Option<Self> {
        let Launch {
            unit,
            profile,
            name,
            place,
            joint,
            size,
            target,
            ..
        } = launch;
        let state = unit.state();
        let definition = profile.borg.projectiles.get(name.as_str())?;
        let Departure {
            origin,
            aimed,
            unaimed,
            target_offset,
        } = Departure::new(definition, unit, place, target.map(|target| target.point));
        let needs_aim = definition.homing.is_some_and(|homing| homing.needs_aim);
        let followed = target.filter(|target| {
            let distance = target.point.distance(state.position);
            let is_near = definition.follows_from_afar || distance <= profile.borg.ranges.shot;
            is_near && (aimed.is_some() || !needs_aim)
        });
        let direction = aimed
            .or_else(|| raised(definition, unit, origin))
            .unwrap_or(unaimed);
        let lob = definition.lob.as_ref().map(|definition_of_lob| {
            let mut lob = Lob::new(definition_of_lob, direction * definition.speed);
            // What does not follow its target is still thrown to where it is.
            if let Some(target) = target.filter(|_| followed.is_none()) {
                lob.reach(definition_of_lob, target.point + target_offset - origin);
            }
            lob
        });
        let origin = origin + direction * definition.start;
        let joints = definition.higher_joints.iter();
        let joints = joints.map(|&joint| (joint, unit.pose().joint(Some(joint)).translation.into()));
        let higher = target.and_then(|target| nearest_above(joints, target.point));
        let joint = joint.or(higher);
        let home = joint.map_or_else(|| unit.muzzle(definition), |joint| unit.pose().joint(Some(joint)));
        let look = ProjectileLook {
            height: definition.height_axis.map_or(Vec3::Y, |axis| {
                let other = definition
                    .height_joint
                    .map(|joint| unit.pose().joint(Some(joint)));
                let joint = other.or(place).unwrap_or(home);
                joint.transform_vector3(axis.into()).normalize_or(Vec3::Y)
            }),
            turn: definition.turn.into(),
            proportions: definition.proportions.into(),
            is_upright: definition.stays_upright,
            // It turns with its unit until something else turns it, not with its way.
            facing: definition.stays_upright.then(|| state.facing.vector()),
            ..ProjectileLook::default()
        };
        let shape = BeamShape {
            length: direction.length(),
            width: definition.size * size * state.size,
        };
        let mut swing = ActiveSwing::new(definition.swing.as_str().into());
        swing.follow(profile.swing(&swing.name), SwingClock::Ticks(0));
        let behaviour = definition.behaviour.as_ref();
        let behaviour = behaviour.and_then(|id| behaviours.get(id).cloned());
        let mut projectile = Self {
            owner: launch.owner,
            // The tip of a beam is ahead of its end from the start.
            position: match definition.beam {
                Some(_) => origin + direction,
                None => origin,
            },
            direction,
            ticks: 0,
            team: launch.team,
            swing,
            number: launch.number,
            health: definition.health,
            weight: definition.weight.unwrap_or_default(),
            is_harmless: false,
            support: None,
            wall_push: Vec3::ZERO,
            is_abandoned: false,
            is_lost: false,
            spares_owner: false,
            previous: origin,
            phase: ProjectilePhase::Flying,
            target: followed.map(|target| target.what),
            target_offset,
            origin,
            speed: definition.speed,
            maximum_speed: definition.maximum_speed,
            alteration: Alteration::default(),
            lob,
            ray: definition.ray.as_ref().map(|ray| Ray::new(ray, unit, place)),
            scale: state.size,
            shape,
            previous_shape: shape,
            previous_direction: direction,
            look,
            previous_look: look,
            pieces: PieceStates::default(),
            previous_pieces: PieceStates::default(),
            strand: Strand::default(),
            previous_strand: Strand::default(),
            shown_from: 0,
            locks_aim: false,
            is_still: false,
            conduct: Conduct::new(behaviour),
            joint: joint.or(definition.joint),
            home,
            previous_home: home,
            dealings: Dealings::default(),
            goal: followed.map(Aimable::from),
            host: None,
            is_safe: false,
            can_be_aimed_at: true,
            is_pulling: false,
            is_replaced: false,
            pull_speed: 0.0,
            has_struck: false,
            contact: None,
            has_struck_obstacle: false,
            has_met_guard: false,
            is_struck: false,
            is_renewed: false,
            is_called: false,
            has_met_wall: false,
            is_outside: false,
            is_swallowed: false,
            tail: None,
            previous_tail: None,
            strikes_along: false,
            runners: Runners::default(),
            runner_sounds: Vec::new(),
            left: Vec::new(),
            spent: Vec::new(),
            regained: Vec::new(),
            opened: Vec::new(),
            wants_target: None,
            sounds: definition.sound.iter().cloned().map(UnitSound::far).collect(),
            sights: Vec::new(),
            effects: Vec::new(),
            trails: vec![TrailPlaces::default(); definition.trails.len()],
            delay: launch.delay,
            extra: extra(profile, &name, launch.extra),
            seed: launch.number,
            chance: Luck::with_seed(launch.number),
            swing_start: 0,
            profile: Arc::clone(profile),
            name,
        };
        if let Some(ray) = &definition.ray {
            projectile.stay(definition, ray, unit);
        }
        projectile
            .sights
            .push(ProjectileSight::Leaving(projectile.placement()));
        projectile.follow_trails();
        Some(projectile)
    }

    /// The borg that shot it.
    #[must_use]
    pub const fn profile(&self) -> &Arc<UnitProfile> {
        &self.profile
    }

    /// What it is.
    #[must_use]
    pub fn definition(&self) -> Option<&ProjectileDefinition> {
        self.profile.borg.projectiles.get(self.name.as_str())
    }

    /// Far end of a held ray's strike line. Its position is the emitter.
    #[must_use]
    pub fn ray_tip(&self) -> Option<Vec3> {
        self.ray.as_ref().map(|ray| ray.tip)
    }

    /// Hit points left, if it can be destroyed.
    #[must_use]
    pub const fn health(&self) -> Option<f32> {
        self.health
    }

    /// The unit it follows, if it follows one.
    #[must_use]
    pub const fn target(&self) -> Option<UnitId> {
        match self.target {
            Some(Struck::Unit(unit)) => Some(unit),
            _ => None,
        }
    }

    /// Follows something else from now on, or nothing any more.
    pub(super) fn aim(&mut self, goal: Option<Aimable>) {
        self.target = goal.map(|goal| goal.what);
        self.goal = goal;
    }

    /// What the units can aim at, if they can for now.
    pub(in crate::battle) fn aimable(&self) -> Option<Aimable> {
        self.can_be_aimed_at.then(|| self.mark())?
    }

    /// What the units aim at when they can.
    pub(in crate::battle) fn mark(&self) -> Option<Aimable> {
        let volume = &self.target_shell()?.hit.volume;
        let (_, scale) = self.hit_scales();
        Some(Aimable {
            what: Struck::Thing(self.number),
            unit: self.owner,
            place: self.position,
            centre: self.placement().transform_point3(volume.centre.into()),
            radius: volume.shape.radius() * scale,
            hip_height: 0.0,
            height: 0.0,
        })
    }

    /// Whether those that look for another target pass it over.
    pub(in crate::battle) fn is_passed_over(&self) -> bool {
        self.target_shell().is_none_or(|shell| shell.is_passed_over)
    }

    /// The volume the units aim at when they can.
    fn target_shell(&self) -> Option<&SwingShell> {
        let mut shells = self.swing.shells(self.profile.swing(&self.swing.name));
        shells.find(|shell| shell.is_target && self.meets_things())
    }

    /// Transform from its model to the world.
    pub(in crate::battle) fn placement(&self) -> Affine3A {
        placement_at(self.position, self.direction, &self.look, self.shape.width)
    }

    /// Transform from its model to the world, `share` of a tick after the previous one.
    #[must_use]
    pub fn placement_between(&self, share: f32) -> Affine3A {
        let direction = self.previous_direction.lerp(self.direction, share);
        let look = self.previous_look.towards(&self.look, share);
        let shape = self.previous_shape.towards(&self.shape, share);
        let place = self.previous.lerp(self.position, share);
        placement_at(place, direction.normalize_or(self.direction), &look, shape.width)
    }

    /// Ticks since its pieces started.
    pub(super) const fn age(&self) -> u32 {
        self.ticks.saturating_sub(self.shown_from + 1)
    }

    /// Makes its pieces what they are some ticks after they start.
    pub(super) const fn set_age(&mut self, age: u32) {
        self.shown_from = self.ticks.saturating_sub(age + 1);
    }

    /// The transforms from its model to the world it goes through in a tick, from the first one to the last one.
    pub(in crate::battle) fn passage(&self) -> (Affine3A, Affine3A) {
        let width = self.shape.width;
        let at = |place, width| placement_at(place, self.direction, &self.look, width);
        match &self.ray {
            // A ray strikes along its whole length once it is out.
            Some(ray) if self.ticks > 0 => (at(self.position, width), at(ray.tip, width)),
            Some(_) => (self.placement(), self.placement()),
            None if self.strikes_along => {
                let tail = self.tail.unwrap_or(self.position);
                (at(tail, width), at(self.position, width))
            }
            None => {
                let (way, width) = (self.previous_direction, self.previous_shape.width);
                let previous = placement_at(self.previous, way, &self.previous_look, width);
                (previous, self.placement())
            }
        }
    }

    /// Whether that passage is a line that strikes all along, even when its hits have just started.
    pub(in crate::battle) const fn is_line(&self) -> bool {
        self.ray.is_some() || self.strikes_along
    }

    /// Size its unit had when it left.
    pub(in crate::battle) const fn scale(&self) -> f32 {
        self.scale
    }

    /// What its size is multiplied by, for a unit of the usual size.
    pub(in crate::battle) fn size(&self) -> f32 {
        self.shape.width / self.scale
    }

    /// Changes its size, given for a unit of the usual size.
    pub(super) fn resize(&mut self, size: f32) {
        self.shape.width = size * self.scale;
    }

    /// Starts its swing again, as if it had just left.
    pub(in crate::battle) fn restart_swing(&mut self) {
        self.start_swing(self.swing.name.clone());
    }

    /// Strikes with another swing of the borg, or with none when it has no name.
    pub(super) fn start_swing(&mut self, name: ImmutableString) {
        self.swing_start = self.ticks;
        self.swing = ActiveSwing::new(name);
        self.follow_swing();
    }

    /// A whole number from 0 to the one before `count`.
    pub(crate) fn random(&mut self, count: INT) -> INT {
        self.chance.number(count)
    }

    /// A place given along the axes of the joint of its owner.
    pub(crate) fn at_home(&self, place: Vec3) -> Vec3 {
        self.home.transform_point3(place)
    }

    /// Where a place is along the axes of the joint of its owner.
    pub(crate) fn in_home(&self, place: Vec3) -> Vec3 {
        self.home.inverse().transform_point3(place)
    }

    /// A direction given along the axes of the joint of its owner.
    pub(crate) fn along_home(&self, way: Vec3) -> Vec3 {
        self.home.transform_vector3(way).normalize_or(self.direction)
    }

    /// Whether it has lasted its ticks.
    pub(super) fn is_over(&self) -> bool {
        self.definition()
            .is_none_or(|definition| self.ticks >= definition.lifetime)
    }

    /// Makes it disappear at once.
    pub(in crate::battle) fn vanish(&mut self) {
        self.phase = ProjectilePhase::Gone;
    }

    /// Takes what it has been heard doing since the last call, and where.
    pub(in crate::battle) fn take_sounds(&mut self) -> Vec<(UnitSound, Vec3)> {
        let mut heard = std::mem::take(&mut self.runner_sounds);
        let place = self.position;
        heard.extend(self.sounds.drain(..).map(|sound| (sound, place)));
        heard
    }

    /// Makes what runs along the line it draws go on for one tick.
    pub(super) fn send_runners(&mut self) {
        let profile = Arc::clone(&self.profile);
        let definition = profile.borg.projectiles.get(self.name.as_str());
        let definition = definition.and_then(|definition| definition.runners.as_ref());
        let definition = definition.filter(|runners| self.strikes_along || !runners.waits);
        let Some((definition, (start, end))) = definition.zip(self.runner_line(1.0)) else {
            return;
        };
        let length = start.distance(end);
        let is_heard = self
            .runners
            .advance(definition, length, self.scale, self.chance.source());
        let start = if definition.goes_back { end } else { start };
        let sound = definition.sound.clone().filter(|_| is_heard);
        self.runner_sounds
            .extend(sound.map(|sound| (UnitSound::far(sound), start)));
    }

    /// Takes what has been seen of what it does since the last call.
    pub(in crate::battle) fn take_sights(&mut self) -> Vec<ProjectileSight> {
        if self.effects.is_empty() {
            return std::mem::take(&mut self.sights);
        }
        let placement = self.placement();
        let effects = std::mem::take(&mut self.effects).into_iter();
        let shown = effects.map(|effect| ProjectileSight::Shown { effect, placement });
        std::mem::take(&mut self.sights)
            .into_iter()
            .chain(shown)
            .collect()
    }

    /// Takes what it has left behind since the last call, which waits for some ticks before it appears.
    pub(in crate::battle) fn take_left(&mut self, wait: u32) -> Vec<Legacy> {
        let left = std::mem::take(&mut self.left).into_iter();
        left.map(|what| Legacy::new(self, what, wait)).collect()
    }

    /// Goes over to another unit.
    pub(super) fn join(&mut self, owner: UnitId, team: usize, profile: Arc<UnitProfile>) {
        self.owner = owner;
        self.team = team;
        self.profile = profile;
    }

    /// Follows its target no more.
    pub(super) const fn lose_target(&mut self) {
        self.target = None;
        self.goal = None;
    }

    /// Distance it covers in a tick.
    pub(super) fn velocity(&self) -> Vec3 {
        self.lob
            .as_ref()
            .map_or(self.direction * self.speed, |lob| lob.velocity)
    }

    /// What each tick takes from its vertical speed.
    pub(super) fn gravity(&self) -> f32 {
        self.lob.as_ref().map_or(0.0, Lob::gravity)
    }

    /// Takes the names of the ammunition it has taken a shot from since the last call.
    pub(super) fn take_spent(&mut self) -> Vec<ImmutableString> {
        std::mem::take(&mut self.spent)
    }

    /// Takes the names of the ammunition it has given a shot back to since the last call.
    pub(super) fn take_regained(&mut self) -> Vec<ImmutableString> {
        std::mem::take(&mut self.regained)
    }

    /// Follows what its unit aims at, or nothing more, if it has just asked for it.
    pub(super) fn choose_target(&mut self, aimed: Option<Target>) {
        if let Some(wants) = self.wants_target.take() {
            self.target = aimed.filter(|_| wants).map(|target| target.what);
            self.target_offset = Vec3::ZERO;
        }
    }

    /// Takes the names of the openings of its owner it has asked for since the last call.
    pub(super) fn take_opened(&mut self) -> Vec<ImmutableString> {
        std::mem::take(&mut self.opened)
    }

    /// The axes, at its size, of something that goes along a direction from a place.
    pub(super) fn frame(&self, place: Vec3, direction: Vec3, height: Vec3) -> Affine3A {
        let axes = pointing_with_height(direction, height);
        Affine3A::from_mat3_translation(axes * self.shape.width, place)
    }

    /// Forgets how it was before its last movement.
    pub(in crate::battle) fn settle(&mut self) {
        self.previous = self.position;
        if let Some(ray) = &mut self.ray {
            ray.previous_tip = ray.tip;
        }
        self.previous_direction = self.direction;
        self.previous_shape = self.shape;
        self.previous_look = self.look;
        self.previous_pieces = self.pieces.clone();
        self.previous_strand = self.strand.clone();
        self.previous_tail = self.tail;
    }

    /// Team of the unit that shot it.
    #[must_use]
    pub const fn team(&self) -> usize {
        self.team
    }

    /// Whether it goes on without striking anything until nothing is left of it.
    pub(super) fn is_fading(&self) -> bool {
        self.phase == ProjectilePhase::Fading
    }

    /// Whether nothing is left of it.
    pub(in crate::battle) fn is_gone(&self) -> bool {
        self.phase == ProjectilePhase::Gone
    }

    /// How it pulls the others, if it does now.
    pub(super) fn pull(&self) -> Option<Pull> {
        let definition = self.definition()?.pull?;
        (self.is_pulling && !self.is_gone()).then_some(Pull {
            owner: self.owner,
            number: self.number,
            place: self.position,
            definition,
        })
    }
}

impl AsRef<Self> for Projectile {
    fn as_ref(&self) -> &Self {
        self
    }
}

impl AsMut<Self> for Projectile {
    fn as_mut(&mut self) -> &mut Self {
        self
    }
}

/// Transform from the model of something that goes along a direction to the world.
fn placement_at(position: Vec3, direction: Vec3, look: &ProjectileLook, width: f32) -> Affine3A {
    let size = Mat3::from_diagonal(look.proportions * width);
    Affine3A::from_mat3_translation(look.axes(direction) * size, position + look.shift)
}

/// The values of a projectile that only its behaviour reads, as the scripts see them, `own` being those it leaves with.
fn extra(profile: &UnitProfile, name: &str, own: Map) -> Dynamic {
    let written = || {
        let borg = profile.script_value.as_map_ref().ok()?;
        let projectiles = borg.get(PROJECTILES)?.as_map_ref().ok()?;
        let projectile = projectiles.get(name)?.as_map_ref().ok()?;
        projectile.get(EXTRA).cloned()
    };
    let written = written().unwrap_or_else(|| Map::new().into());
    if own.is_empty() {
        return written;
    }
    match written.clone().try_cast::<Map>() {
        Some(mut values) => {
            values.extend(own);
            values.into()
        }
        _ => written,
    }
}

/// The nearest of some joints to a place, unless it is under that place.
fn nearest_above(joints: impl Iterator<Item = (usize, Vec3)>, place: Vec3) -> Option<usize> {
    let gap = |joint: &(usize, Vec3)| joint.1.distance(place);
    let nearest = joints.min_by(|first, second| gap(first).total_cmp(&gap(second)));
    let above = nearest.filter(|(_, joint)| place.y <= joint.y);
    above.map(|(joint, _)| joint)
}

/// Direction in which a projectile that falls leaves, when it is raised to come down on its target.
fn raised(definition: &ProjectileDefinition, unit: &BattleUnit, origin: Vec3) -> Option<Vec3> {
    let lob = definition.lob.as_ref()?;
    let raising = lob.raising?;
    let target = unit.state().known_target();
    let angle = target.map_or(0.0, |target| {
        lob_angle(lob, definition.speed, target.point - origin)
    });
    let Some(hinge) = raising.hinge else {
        let target = unit.state().target;
        let way = target.and_then(|target| (target.point - origin).with_y(0.0).try_normalize());
        let way = way.unwrap_or_else(|| unit.state().facing.vector());
        return Some(way * libm::cosf(angle) + Vec3::Y * libm::sinf(angle));
    };
    // A joint turns down around its axis.
    let turn = Quat::from_axis_angle(hinge.around.into(), -angle);
    let axis = turn * Vec3::from(definition.axis?);
    let joint = unit.pose().joint(Some(hinge.joint));
    joint.transform_vector3(axis).try_normalize()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_leaves_from_the_nearest_joint_unless_its_target_is_above_it() {
        let joints = [(3, Vec3::new(9.0, 5.0, 0.0)), (4, Vec3::new(-9.0, 5.0, 0.0))];
        let nearest = |place| nearest_above(joints.into_iter(), place);
        assert_eq!(nearest(Vec3::new(20.0, 0.0, 3.0)), Some(3));
        assert_eq!(nearest(Vec3::new(-20.0, 5.0, 3.0)), Some(4));
        assert_eq!(nearest(Vec3::new(-20.0, 6.0, 3.0)), None);
    }
}
