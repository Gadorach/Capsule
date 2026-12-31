mod aiming;
mod clip_movement;
mod guns;
mod head;
mod parts;
mod steps;
mod stopping;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use capsule_content::definition::borg::BorgDefinition;
use capsule_content::definition::borg::combat::{AmmunitionDefinition, AttackRanges};
use capsule_content::definition::borg::part::ShownPart;
use capsule_model::trail::TrailCarrier;
use glam::{Affine3A, Quat, Vec2, Vec3};
use rhai::{INT, ImmutableString};

use super::outside_push::OutsidePush;
use super::spent_ammunition::spent_ammunition;
use super::{
    ActiveSwing, Aimable, AmmunitionState, AnimationState, ArrivalState, CameraRequest, CarrierId,
    ConditionOrder, ConditionState, DepartureState, FallenUnit, FeetState, GlowRequest, GunTurn, HitReport,
    LayerState, LimbState, MeasuredJoint, MusicCall, OpeningState, PartChange, PartPlace, PartState,
    PartnerState, Ride, ShotOrder, Target, UnitBurst, UnitDouble, UnitId, UnitPose, UnitProfile, UnitSound,
    UpperReturn,
};
use crate::angle::Heading;
use crate::arena::StandingPlatform;
use crate::luck::Luck;

/// Everything that changes in a unit during a battle.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct UnitState {
    /// Its place, which its feet are at while it stands.
    pub position: Vec3,
    /// How high over its place its feet are, which is how early it lands.
    pub feet_lift: f32,
    /// Speed along its heading, in distance per tick.
    pub speed: f32,
    /// Speed upwards, in distance per tick.
    pub vertical_speed: f32,
    /// Change of the speed at each tick.
    pub acceleration: f32,
    /// Change of the vertical speed at each tick in the air.
    pub gravity: f32,
    /// Direction of its speed.
    pub heading: Heading,
    /// Direction it looks at.
    pub facing: Heading,
    /// Turn of the upper body from the direction it looks at, in degrees.
    pub torso_turn: f32,
    /// How far its waist turns the upper body.
    pub waist: GunTurn,
    /// Distance covered towards the held direction in this tick, apart from its speed.
    pub drift: f32,
    /// Whether it moves freely and falls, instead of following the floor.
    pub flies: bool,
    /// Whether it stays where it stands as long as its move would take it off the floor, its speeds passing meanwhile.
    pub keeps_ground: bool,
    /// Whether only its clip and what pushes it move it in this tick, its speeds waiting for the next one.
    pub stays_put: bool,
    /// Whether what it does was already over at the end of the last tick, so that what follows starts in this one.
    pub ends_at_once: bool,
    /// Whether its clip takes it where it looks, whatever way its speed goes.
    pub clip_goes_ahead: bool,
    /// Whether its clip only takes it once it has turned: it looks at its target before that step, which goes its new way.
    pub clip_comes_last: bool,
    /// Where its clip has taken it in this tick, which it has yet to go to.
    pub(crate) clip_step: Vec3,
    /// Where it went in the last tick.
    pub last_movement: Vec3,
    /// How far the bodies around it and the stage have pushed it in the last tick.
    pub(crate) crowding: Vec3,
    /// What pushes it in its next movement.
    pub(crate) outside_push: OutsidePush,
    /// Movement it had before its action, which goes on apart from its speeds.
    pub momentum: Vec3,
    /// Share of its momentum it keeps at each tick.
    pub glide: f32,
    /// What quick moves and flying consume.
    pub gauge: f32,
    /// Jumps made since it left the ground.
    pub air_jumps: INT,
    /// Steepest slope it lands on, in degrees.
    pub slope_limit: f32,
    /// Whether it stands on the floor.
    pub grounded: bool,
    /// How high its feet are above the floor.
    pub floor_gap: f32,
    /// The unit it stands on, if it stands on one.
    pub(crate) ride: Option<Ride>,
    /// Ticks spent in the air since it left the ground.
    pub air_ticks: INT,
    /// Ticks spent on the ground since it landed.
    pub floor_ticks: INT,
    /// What the whole body does.
    pub body: LayerState,
    /// Number of clips and of sequences it has started.
    pub(crate) play_count: u32,
    /// Number of actions it has started.
    pub(crate) act_count: u32,
    /// What the upper body does apart from the rest.
    pub upper: Option<LayerState>,
    /// How the upper body comes back to what the legs play, after its own action.
    pub return_of_upper: Option<UpperReturn>,
    /// Whether the running expressions are the ones of the upper body.
    pub(crate) acts_with_upper: bool,
    /// The parts of its body that are not always there, or that it has lost.
    pub parts: BTreeMap<String, PartState>,
    /// What its routines change in the parts of its body, by name.
    pub part_changes: BTreeMap<String, PartChange>,
    /// The joints its routines measure, by slot.
    pub(crate) measured: BTreeMap<usize, MeasuredJoint>,
    /// Its double, if it has one.
    pub double: Option<UnitDouble>,
    /// How little it is seen through, or nothing when it is not.
    pub opacity: Option<f32>,
    /// How much it turns what whirls around it in this tick, in degrees, or nothing when that goes at its own pace.
    pub whirl_turn: Option<f32>,
    /// Moments of the colours of some effects it makes, by their names, instead of the one of its team.
    pub effect_frames: BTreeMap<String, f32>,
    /// Where its joints hold the parts that its routines follow, by name.
    pub part_places: BTreeMap<String, PartPlace>,
    /// How far its whole body points up around its feet, in degrees.
    pub pitch: f32,
    /// How far its whole body points up around its hips, in degrees, which is how its attacks aim.
    pub tilt: f32,
    /// How far its whole body leans to its right, in degrees.
    pub roll: f32,
    /// How far the joints of its guns and the one of its head have turned, by slot.
    pub gun_turns: BTreeMap<usize, GunTurn>,
    /// Whether it fights on its other side, for the borgs that have two.
    pub fights_mirrored: bool,
    /// What the size of some joints along each of their axes is multiplied by, by slot.
    pub joint_sizes: BTreeMap<usize, Vec3>,
    /// Angles around X, Y and Z some joints are turned by besides their clips, in degrees, by slot.
    pub joint_angles: BTreeMap<usize, Vec3>,
    /// How far some joints are moved besides their clips, along the axes of the ones that hold them, by slot.
    pub joint_shifts: BTreeMap<usize, Vec3>,
    /// Part of the model that each part of its body shows, as its sequences want, by name.
    pub shown_parts: BTreeMap<String, ShownPart>,
    /// Distances to the target at which it attacks in a way or another.
    pub ranges: AttackRanges,
    /// Where the joints that remember it last aimed, by slot.
    pub(crate) last_aims: BTreeMap<usize, GunTurn>,
    /// How far the parts of its body that let something in or out are open.
    pub openings: BTreeMap<String, OpeningState>,
    /// The names of what it has shot that is still there.
    pub(crate) launched: Vec<ImmutableString>,
    /// The other units that have been defeated since it last acted.
    pub(crate) fallen: Vec<FallenUnit>,
    /// The gun that is the closest to its target.
    pub(crate) nearest_gun: ImmutableString,
    /// The guns that cover the place it aims at.
    pub(crate) covering_guns: Vec<ImmutableString>,
    /// Its level, from 0.
    pub level: i32,
    /// Its team.
    pub team: usize,
    /// Whether it is the first borg of the one who leads it.
    pub is_first: bool,
    /// Hit points left.
    pub health: f32,
    /// Hit points it starts with.
    pub maximum_health: f32,
    /// What the hits take before they interrupt it.
    pub poise: f32,
    /// What the hits take before it falls.
    pub balance: f32,
    /// Ticks it stays still because of a hit.
    pub freeze_ticks: INT,
    /// Ticks since a hit has interrupted it, those it stayed still included.
    pub reaction_ticks: INT,
    /// Ticks since the rules of the battle have last run for it, more than one after the stop of a hit.
    pub elapsed_ticks: INT,
    /// Whether nothing can hit it.
    pub is_protected: bool,
    /// Joints whose parts the hits hurt, or nothing when they hurt the whole body.
    pub exposed_joints: Option<Vec<usize>>,
    /// Where the next unit that its strikes lift comes down, when they lift any.
    pub leads_to: Option<Vec3>,
    /// Whether it does what its player or the machine asks, unlike before and after a battle or while it appears.
    pub is_led: bool,
    /// How far it is, while it appears.
    pub arrival: Option<ArrivalState>,
    /// Ticks nothing can hit it after it has appeared.
    pub safe_ticks: u32,
    /// What lasts on it, by name.
    pub conditions: BTreeMap<ImmutableString, ConditionState>,
    /// Conditions it is asked to receive.
    pub(crate) suffered: Vec<ConditionOrder>,
    /// Names of the conditions it is asked to lose.
    pub(crate) cured: Vec<ImmutableString>,
    /// Whether it withstands what touches it.
    pub(crate) withstands: bool,
    /// Whether what a hit gives it is seen instead of the spark of the hit.
    pub(crate) hides_spark: bool,
    /// Whether what guards its own body guards nothing, and is struck as the rest of it.
    pub(crate) is_guardless: bool,
    /// Whether it no longer knows where its target is.
    pub is_aimless: bool,
    /// Turn of its whole body from the direction it looks at, in degrees.
    pub spin: f32,
    /// How far from its place its body is.
    pub shift: Vec3,
    /// Whether it uses its burst.
    pub is_bursting: bool,
    /// What it knows of the burst of its team.
    pub burst: UnitBurst,
    /// What it knows of the unit it becomes one with, or is one with.
    pub partner: Option<PartnerState>,
    /// How far it is in what brings the two together.
    pub fusion_step: INT,
    /// Whether it is ready to be one with the other.
    pub fuses: bool,
    /// Whether it is a part of the borg the other one moves.
    pub is_carried: bool,
    /// Whether the unit is ready for what it does together with its partner.
    pub is_ready: bool,
    /// What the time of its moves is multiplied by.
    pub tempo: f32,
    /// What the time of its reloads is multiplied by, besides the one of its moves.
    pub reload_tempo: f32,
    /// What the time of its clips is multiplied by, besides the one of its moves.
    pub clip_tempo: f32,
    /// What the length of its moves is multiplied by.
    pub stride: f32,
    /// Size of its model, 1 being the size it is stored at.
    pub size: f32,
    /// Part of a step of its own time that has passed.
    pub(crate) spare_time: f32,
    /// Whether it has no hit points left.
    pub is_defeated: bool,
    /// Whether its team has won and it can show it.
    pub has_won: bool,
    /// Whether it explodes in this tick.
    pub(crate) explodes: bool,
    /// Whether another borg of its squad can take its place while it is still well.
    pub has_reserve: bool,
    /// Whether it leaves the battle for another borg of its squad.
    pub leaves: bool,
    /// How far it is once it leaves.
    pub departure: Option<DepartureState>,
    /// Whether it has left the battle.
    pub is_gone: bool,
    /// Number between 0 and 1 that changes at every tick.
    pub chance: f32,
    /// What the numbers it draws come from.
    pub(crate) luck: Luck,
    /// What it aims at.
    pub target: Option<Target>,
    /// The place of its body it aims from.
    pub aim_origin: Vec3,
    /// The place of its hips.
    pub hips: Vec3,
    /// The way its hips face as its clip holds them, or nowhere without any.
    pub(crate) hips_way: Vec3,
    /// Everything of the other teams it can aim at.
    pub(crate) foes: Arc<[Aimable]>,
    /// The point it aims at, which is far ahead without any target.
    pub aim_point: Vec3,
    /// Whether its body touches the one of its target.
    pub touches_target: bool,
    /// Whether its body already touched the one of its target before its last movement, or while a hit held it since.
    pub was_touching_target: bool,
    /// Whether its body touches something that stands on the stage.
    pub touches_obstacle: bool,
    /// The units its body touches.
    pub touched_units: Vec<UnitId>,
    /// Whether a wall stopped it in this tick.
    pub touches_wall: bool,
    /// Whether walls held it between them in this tick, which only leaves it a way up.
    pub is_wedged: bool,
    /// Direction the edge of the stage sends it back in, when it has just gone against it.
    pub rebound: Option<Heading>,
    /// Whether a ceiling stopped it in this tick.
    pub touches_ceiling: bool,
    /// Names of what it has shot that waits for it to do something else.
    pub held: BTreeSet<ImmutableString>,
    /// What it can still shoot.
    pub ammunition: BTreeMap<String, AmmunitionState>,
    /// The ammunition of the button of the attack it has started last, when nothing was left of it.
    pub(crate) empty_ammunition: Option<ImmutableString>,
    /// The ammunition it has just wanted to shoot in vain, which its team is told of.
    pub(crate) missed_ammunition: BTreeSet<ImmutableString>,
    /// Hit points that the last hit on it, or on something of it, takes.
    pub damage: f32,
    /// Name of the borg it is.
    pub form: ImmutableString,
    /// Colour this borg has.
    pub colour: ImmutableString,
    /// Hit points it takes back once every hit of the tick is given.
    pub(crate) regained: f32,
    /// Last hit it received.
    pub hit: Option<HitReport>,
    /// Last hit it gave.
    pub strike: Option<HitReport>,
    /// Whether something it has shot has hit something for it in this tick.
    pub(crate) touches_afar: bool,
    /// Whether something it has shot has hit something for it in the last tick.
    pub(crate) has_just_touched_afar: bool,
    /// Projectiles it asks to shoot.
    pub(crate) shots: Vec<ShotOrder>,
    /// What it calls in this tick, which something it has shot can hear.
    pub(crate) calls: Vec<ImmutableString>,
    /// Whether it lets go of the rays it holds in this tick.
    pub(crate) lets_go: bool,
    /// Projectile that leaves at the next shot, for each name an action can ask for.
    pub(crate) turns: BTreeMap<ImmutableString, usize>,
    /// Role of the action a hit makes it start.
    pub(crate) interruption: Option<ImmutableString>,
    /// Borg it turns into when it starts that action.
    pub(crate) interruption_form: Option<ImmutableString>,
    /// Colour it has as that borg, its own one when there is none.
    pub(crate) interruption_colour: Option<ImmutableString>,
    /// What it is heard doing in this tick.
    pub(crate) sounds: Vec<UnitSound>,
    /// What it shows in this tick, by the names of the effects.
    pub(crate) effects: Vec<ImmutableString>,
    /// Whether it has stepped heavily in this tick.
    pub(crate) has_trodden: bool,
    /// Pattern the controller of its player starts to vibrate with.
    pub(crate) rumble: Option<u32>,
    /// Other music it asks for.
    pub(crate) music: Option<MusicCall>,
    /// Ticks it has just asked everyone else to stand still for.
    pub(crate) stops_time: Option<u32>,
    /// Whether everyone but one unit stands still.
    pub(crate) time_is_stopped: bool,
    /// Whether the others stood still for it in the last tick.
    pub(crate) was_waited_for: bool,
    /// What it asks of the camera of its player.
    pub(crate) camera: Option<CameraRequest>,
    /// The colours it asks to be added to its own.
    pub(crate) glows: Vec<GlowRequest>,
}

impl UnitState {
    /// The way in the world that goes along the axes of a joint its routines measure, as it was after the last tick.
    pub(crate) fn along_joint(&self, slot: INT, way: Vec3) -> Vec3 {
        let measured = usize::try_from(slot)
            .ok()
            .and_then(|slot| self.measured.get(&slot));
        measured.map_or(Vec3::ZERO, |joint| joint.axes * way)
    }

    /// Gives the unit the parts and the balance of a borg, and all its ammunition.
    pub(crate) fn equip(
        &mut self,
        borg: &BorgDefinition,
        ammunition: BTreeMap<String, AmmunitionDefinition>,
    ) {
        self.poise = borg.resilience.poise;
        self.balance = borg.resilience.balance;
        self.size = borg.body.scale;
        let parts = borg.parts.iter().filter(|(_, part)| part.drawn.is_some());
        self.held.clear();
        self.parts = parts
            .map(|(name, part)| (name.clone(), PartState::new(part)))
            .collect();
        let openings = borg.openings.iter();
        self.openings = openings
            .map(|(name, &definition)| (name.clone(), OpeningState::new(definition)))
            .collect();
        self.part_changes.clear();
        self.part_places.clear();
        self.joint_sizes.clear();
        self.joint_angles.clear();
        self.joint_shifts.clear();
        self.ranges = borg.ranges;
        self.ammunition = ammunition
            .into_iter()
            .map(|(name, definition)| (name, AmmunitionState::new(definition)))
            .collect();
    }

    /// Lets a tick of one of its conditions pass, and tells whether it goes on.
    pub(crate) fn pass_condition(&mut self, name: &str) -> bool {
        let condition = self.conditions.get_mut(name);
        condition.is_some_and(|condition| {
            condition.ticks = condition.ticks.saturating_sub(1);
            condition.ticks > 0
        })
    }

    /// What the running expressions act on.
    pub(crate) fn layer(&self) -> &LayerState {
        match &self.upper {
            Some(upper) if self.acts_with_upper => upper,
            _ => &self.body,
        }
    }

    /// What the running expressions act on.
    pub(crate) fn layer_mut(&mut self) -> &mut LayerState {
        match &mut self.upper {
            Some(upper) if self.acts_with_upper => upper,
            _ => &mut self.body,
        }
    }

    /// Starts what its layers are asked to play.
    pub(crate) fn start_wanted(&mut self, profile: &UnitProfile) {
        if self.body.gives_tick() {
            self.clip_step = Vec3::ZERO;
        }
        let ticks = self.tempo * self.clip_tempo;
        for layer in std::iter::once(&mut self.body).chain(&mut self.upper) {
            if layer.start_wanted(profile, ticks) {
                self.play_count += 1;
                layer.play = self.play_count;
            }
        }
    }

    /// What its upper body does, or its whole body.
    pub(crate) fn acting_layer(&self) -> &LayerState {
        self.upper.as_ref().unwrap_or(&self.body)
    }

    /// Makes it fight on the sides its sequences have chosen since the last time.
    pub(crate) fn follow_sides(&mut self) {
        let sides = self.layers_mut().map(|layer| std::mem::take(&mut layer.side));
        let sides: Vec<_> = sides.collect();
        for side in sides {
            self.fights_mirrored = side.after(self.fights_mirrored);
        }
    }

    /// Takes a shot from an ammunition, if there is one left.
    pub(crate) fn spend(&mut self, ammunition: &str) -> bool {
        let ammunition = self.ammunition.get_mut(ammunition);
        ammunition.is_some_and(AmmunitionState::take)
    }

    /// Gets a shot of an ammunition back.
    pub(crate) fn regain_shot(&mut self, ammunition: &str) {
        if let Some(ammunition) = self.ammunition.get_mut(ammunition) {
            ammunition.give_back();
        }
    }

    /// Opens a part of its body.
    pub(crate) fn open(&mut self, name: &str) {
        self.openings
            .get_mut(name)
            .into_iter()
            .for_each(OpeningState::open);
    }

    /// Lets a tick pass, and gives the steps of its own time in it.
    pub(crate) fn pass_time(&mut self) -> u32 {
        self.spare_time += self.tempo;
        let steps = self.spare_time.floor();
        self.spare_time -= steps;
        steps as u32
    }

    /// Every layer that plays something.
    pub(crate) fn layers(&self) -> impl Iterator<Item = &LayerState> {
        std::iter::once(&self.body).chain(&self.upper)
    }

    /// Every layer that plays something.
    pub(crate) fn layers_mut(&mut self) -> impl Iterator<Item = &mut LayerState> {
        std::iter::once(&mut self.body).chain(&mut self.upper)
    }

    /// Makes the trails of its weapons follow them.
    pub(crate) fn follow_trails(&mut self, borg: &BorgDefinition, pose: &UnitPose) {
        let movement = self.last_movement;
        for (name, trail) in self.layers_mut().flat_map(|layer| &mut layer.trails) {
            if let Some(definition) = borg.trails.get(name) {
                let part = definition.part.as_ref();
                let part = part.and_then(|name| pose.placed_part(borg, name));
                let carrier = TrailCarrier {
                    placement: part.unwrap_or_else(|| pose.joint(Some(definition.joint))),
                    base: pose.joint(Some(0)),
                    movement,
                };
                trail.advance(&definition.shape(), carrier);
            }
        }
    }

    /// Whether a swing of its body, or something it has shot, has just touched something.
    #[must_use]
    pub fn has_just_touched(&self) -> bool {
        let mut swings = self.layers().filter_map(|layer| layer.swing.as_ref());
        self.has_just_touched_afar || swings.any(ActiveSwing::has_just_touched)
    }

    /// The ammunition of the button of an attack, when nothing is left of it as the attack starts.
    ///
    /// What an attack that goes on has just spent does not count.
    pub(crate) fn find_empty_ammunition(&self, borg: &BorgDefinition, role: &str) -> Option<ImmutableString> {
        if borg.plans.get(role).is_some_and(|plan| plan.goes_on) {
            return None;
        }
        let name = spent_ammunition(borg, role)?;
        let state = self.ammunition.get(name)?;
        (state.definition.maximum > 0 && state.count == 0).then(|| name.into())
    }

    /// Whether something keeps the hits away from it.
    #[must_use]
    pub const fn is_safe(&self) -> bool {
        self.is_protected
            || self.arrival.is_some()
            || self.departure.is_some()
            || self.safe_ticks > 0
            || self.body.is_untouchable
            || self.is_carried
    }

    /// Whether the action of its whole body has a role.
    pub(crate) fn is_doing(&self, role: &str) -> bool {
        self.body.role == role
    }

    /// Whether what it does has one of some stances.
    fn is_in(&self, stances: &[String]) -> bool {
        self.layers()
            .any(|layer| stances.iter().any(|stance| layer.stance == stance.as_str()))
    }

    /// Goes where the unit it is a part of goes, and lives as long as it.
    pub(crate) fn follow(&mut self, driver: &Self) {
        self.is_carried = true;
        self.position = driver.position;
        self.feet_lift = driver.feet_lift;
        self.last_movement = driver.last_movement;
        self.heading = driver.heading;
        self.facing = driver.facing;
        self.pitch = driver.pitch;
        self.tilt = driver.tilt;
        self.roll = driver.roll;
        self.grounded = driver.grounded;
        self.floor_gap = driver.floor_gap;
        self.air_ticks = driver.air_ticks;
        self.floor_ticks = driver.floor_ticks;
        self.health = driver.health;
        self.maximum_health = driver.maximum_health;
        self.is_gone = driver.is_gone;
        self.explodes = false;
    }

    /// Where its feet are.
    #[must_use]
    pub fn feet(&self) -> Vec3 {
        self.position + Vec3::Y * self.feet_lift
    }

    /// Puts its place on the floor that its feet have touched, once what it does is no longer done in the air.
    ///
    /// Feet that were too high over its place do not keep it on another borg nor on an obstacle, which it goes through.
    /// What it plays keeps the turn of the upper body it was shown with, for the pose it would leave.
    pub(crate) fn settle(&mut self) {
        let torso_turn = self.torso_turn;
        for layer in self.layers_mut() {
            layer.animation.shown_torso_turn = torso_turn;
        }
        if self.grounded && !self.flies {
            if self.ride.is_none() || StandingPlatform::holds_from(self.feet_lift) {
                self.position = self.feet();
            } else {
                self.ride = None;
            }
            self.feet_lift = 0.0;
        }
    }

    /// What its upper body plays alone or comes back from, and whether the legs play it too.
    pub(super) fn upper_animation(&self) -> Option<(&AnimationState, bool)> {
        let upper = self.upper.as_ref();
        let upper = upper.map(|upper| (&upper.animation, upper.covers_legs));
        let returning = self.return_of_upper.as_ref();
        upper.or_else(|| returning.map(|returning| (&returning.animation, returning.covers_legs)))
    }

    /// What its legs play.
    pub(crate) fn legs_animation(&self) -> &AnimationState {
        let upper = self.upper_animation().filter(|&(_, covers_legs)| covers_legs);
        let legs = self.body.legs.as_ref().map(|legs| &legs.animation);
        let legs = upper.map(|(animation, _)| animation).or(legs);
        legs.unwrap_or(&self.body.animation)
    }

    /// What the sequence its legs follow says of its feet.
    pub(crate) fn feet_state(&self) -> FeetState {
        let upper = self.upper.as_ref().filter(|upper| upper.covers_legs);
        let legs = self.body.legs.as_ref().and_then(LimbState::own_sequence);
        let sequence = upper.map(|upper| &upper.sequence).or(legs);
        sequence.unwrap_or(&self.body.sequence).feet
    }

    /// Whether it stands on another unit or on something that has been shot, which can take it along.
    #[must_use]
    pub fn stands_on_unit(&self) -> bool {
        self.ride
            .is_some_and(|ride| !matches!(ride.carrier, CarrierId::Solid(_)))
    }

    /// Whether it stands on something else than the floor of the stage.
    #[must_use]
    pub const fn stands_on_carrier(&self) -> bool {
        self.ride.is_some()
    }

    /// How far the clip of its body takes the root of the body for each tick of its own time, or did before it stopped.
    pub(crate) fn clip_speed(&self) -> f32 {
        if self.tempo > 0.0 {
            self.body.last_movement.length() / self.tempo
        } else {
            0.0
        }
    }

    /// Direction the clip of its body takes the root of the body to.
    pub(crate) fn clip_heading(&self) -> Heading {
        let movement = self.body.last_movement;
        self.facing
            .turned(Heading::of(Vec2::new(movement.x, movement.z)).degrees())
    }

    /// Its size at this moment, a unit that becomes a giant being small first.
    #[must_use]
    pub fn shown_size(&self) -> f32 {
        self.arrival.as_ref().map_or(1.0, ArrivalState::share_of_size) * self.size
    }

    /// Whether it has shadows: a unit that leaves has none, and what it does can take them away.
    #[must_use]
    pub fn has_shadows(&self) -> bool {
        let hides_them = self.layers().any(|layer| layer.hides_shadow);
        !hides_them && self.departure.is_none() && self.arrival.as_ref().is_none_or(ArrivalState::has_shadows)
    }

    /// Placement of its model in the world.
    pub(crate) fn placement(&self) -> Affine3A {
        let arrival = self.arrival.as_ref().map_or(Vec3::ONE, ArrivalState::size);
        let departure = self.departure.as_ref().map_or(Vec3::ONE, DepartureState::size);
        Affine3A::from_scale_rotation_translation(
            arrival * departure * self.size,
            Quat::from_rotation_y((self.facing.degrees() + self.spin).to_radians()),
            self.position + self.shift,
        )
    }
}

impl AsRef<Self> for UnitState {
    fn as_ref(&self) -> &Self {
        self
    }
}

impl AsMut<Self> for UnitState {
    fn as_mut(&mut self) -> &mut Self {
        self
    }
}
