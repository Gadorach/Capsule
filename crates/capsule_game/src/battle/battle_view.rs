use capsule_content::asset::{ChangedFiles, PictureReference};
use capsule_content::definition::battle::BattlePlan;
use capsule_content::definition::common::DefinitionId;
use capsule_content::definition::{CameraDefinition, DefinitionKind, StageDefinition};
use capsule_content::layer::DefinitionKey;
use capsule_content::library::ContentLibrary;
use capsule_model::scene::{Framing, ScreenPart};
use capsule_render::scene::{CameraView, Lens, LensShape, Scene, SceneInstance, TranslucentOrder};
use capsule_screen::battle::BattleShot;
use capsule_screen::input::RumbleOrder;
use capsule_simulation::arena::Arena;
use capsule_simulation::battle::{
    Battle, BattleEvent, BattleRules, BattleUnit, Forces, Obstacle, Projectile, UnitThreads, draw_forces,
};
use capsule_simulation::unit::UnitId;
use fastrand::Rng;
use glam::{Affine3A, Vec3};
use tracing::info;

use super::battle_lights::BattleLights;
use super::battle_pace::BattlePace;
use super::camera::{BattleStaging, PathCamera, StagedBattle};
use super::effect::{BattlePictures, EffectPainter};
use super::force_loader::ForceLoader;
use super::loaded_forces::LoadedForces;
use super::piece_look::PieceLook;
use super::piece_veil::PieceVeil;
use super::report::{BattleReport, ReportRequest, SeenSeat};
use super::seat::{BattleSeats, SeatControl, SeatOrder, SeatsOrder, TickInputs};
use super::shadow::ShadowCaster;
use super::snapshot::{PosedUnit, PosedUnitRequest, Snapshot};
use super::stage::{ObstacleView, StageView, Veil, VeilRequest};
use super::stiff_units::StiffUnits;
use super::trail::TrailPainter;
use super::unit_glows::UnitGlows;
use super::{BattleCast, BattleOrder, BattleViewError, ModelLoader};
use crate::audio::{Listener, SoundPlace, SpeechRequest, UnitRequest};
use crate::input::ControlPorts;
use capsule_simulation::sound::BattleSpeakers;

/// What a camera that has not moved yet sees through.
static NO_VEIL: Veil = Veil::nothing();

/// A battle, its models and its views.
#[derive(Debug)]
pub struct BattleView {
    battle: Battle,
    forces: LoadedForces,
    cast: BattleCast,
    stage: StageView,
    obstacles: ObstacleView,
    pictures: BattlePictures,
    /// Way of the light that stretches the shadows.
    shadow_light: Vec3,
    lights: BattleLights,
    glows: UnitGlows,
    camera_definition: CameraDefinition,
    /// How the picture is framed.
    framing: Framing,
    seats: BattleSeats,
    /// How many cameras showed something else than their units in the last tick.
    watching: usize,
    speakers: BattleSpeakers,
    /// The cameras a screen has put in place of those of the players.
    staging: BattleStaging,
    /// What the drawing of the last cameras comes from.
    chance: Rng,
    /// What the last tick has done to the battle.
    pace: BattlePace,
    previous: Snapshot,
    current: Snapshot,
    /// What the camera of each view sees through.
    veils: Vec<Veil>,
    stiff_units: StiffUnits,
}

impl BattleView {
    /// Chooses where the units think and act, which changes nothing else.
    pub const fn set_threads(&mut self, threads: UnitThreads) {
        self.battle.set_threads(threads);
    }

    /// Loads everything a battle needs.
    ///
    /// # Errors
    /// Fails when a choice does not exist, or when its files or scripts are not valid.
    pub fn new(
        library: &ContentLibrary,
        order: BattleOrder,
        loader: &ModelLoader,
    ) -> Result<Self, BattleViewError> {
        let BattleOrder {
            mut plan,
            rules,
            camera,
            mind,
            is_watched,
            seed,
            own_port,
        } = order;
        let stage_definition = library
            .stages
            .get(&plan.stage)
            .ok_or_else(|| unknown(DefinitionKind::Stage, &plan.stage))?;
        let camera_definition = library
            .cameras
            .get(&camera)
            .cloned()
            .ok_or_else(|| unknown(DefinitionKind::Camera, &camera))?;
        let rules = plan.rules.clone().unwrap_or(rules);
        let mut battle = start_battle(library, &rules, stage_definition)?;

        let mut chance = Rng::with_seed(seed);
        let deployment = draw_forces(&mut plan, &library.groups, &mut chance);
        if is_watched {
            leave_to_machine(&mut plan, battle.rules().definition().force.machine_skill);
        }
        let forces = ForceLoader::new(library, loader).load(&plan, &battle.rules().definition().force)?;
        info!(stage = %plan.stage, borgs = forces.profiles.len(), "battle started");
        let orders = seat_orders(&plan);
        let opening = camera_definition.openings.get(&plan.stage).cloned();
        let cast = BattleCast::of(&plan);
        let voices = battle.rules().definition().sounds.voices;
        let speakers = BattleSpeakers::new(library, voices, plan.commanders_speak);
        battle.add_profiles(forces.profiles.values().cloned());
        if let Some(list) = plan.obstacles {
            battle.place_obstacles(Obstacle::of_list(library, &plan.stage, list)?);
            if let Some(turns) = stage_definition.obstacle_turns {
                battle.turn_obstacles(turns);
            }
        }
        battle.deploy(Forces {
            plan,
            mind,
            seed: deployment,
        })?;
        let seats = SeatsOrder {
            definition: camera_definition.clone(),
            shots: library.camera_shots.clone(),
            orders,
            opening: opening.as_ref(),
            own_port,
        };
        let seats = BattleSeats::new(&battle, seats).ok_or(BattleViewError::NoUnit)?;

        let stage = StageView::load(loader, stage_definition)?;
        let obstacles = ObstacleView::load(loader, battle.obstacles())?;
        let shadow_light = ShadowCaster::light_of(stage.lights());
        let units = posed_units(&battle, &forces, shadow_light, None);
        let current = Snapshot::after(None, units, seats.looks());
        Ok(Self {
            pictures: BattlePictures::load(library, battle.rules(), loader)?,
            shadow_light,
            forces,
            lights: BattleLights::new(stage.lights().to_vec(), library.light_fades.clone()),
            glows: UnitGlows::new(library.glows.clone()),
            previous: current.clone(),
            battle,
            cast,
            stage,
            obstacles,
            camera_definition,
            framing: Framing::default(),
            seats,
            watching: 0,
            stiff_units: StiffUnits::default(),
            speakers,
            staging: BattleStaging::default(),
            chance,
            pace: BattlePace::Stopped,
            current,
            veils: Vec::new(),
        })
    }

    /// Shows the models of files that have changed as they are now, the battle going on as it is.
    ///
    /// # Errors
    /// Fails when a file cannot be read, or does not have what the battle shows any more.
    pub fn renew(&mut self, loader: &ModelLoader, changed: &ChangedFiles) -> Result<(), BattleViewError> {
        self.forces.renew(loader, changed)?;
        self.stage.renew(loader, changed)?;
        self.obstacles.renew(loader, changed)?;
        self.pictures = BattlePictures::load(loader.library, self.battle.rules(), loader)?;
        Ok(())
    }

    /// Tells how the picture of the battle is framed.
    pub const fn fit(&mut self, framing: Framing) {
        self.framing = framing;
    }

    /// The battle.
    pub const fn battle(&self) -> &Battle {
        &self.battle
    }

    /// Steps of the battle in a second.
    pub fn tick_rate(&self) -> u32 {
        self.battle.rules().tick_rate()
    }

    /// Where it is and who leads the borgs.
    pub const fn cast(&self) -> &BattleCast {
        &self.cast
    }

    /// Most players who can share the screen.
    pub fn most_players(&self) -> usize {
        let layouts = self.camera_definition.layouts.iter();
        layouts.map(|layout| layout.parts.len()).max().unwrap_or(1)
    }

    /// The unit of the first player.
    pub fn player(&self) -> Option<&BattleUnit> {
        self.battle.unit(self.seats.first()?.unit)
    }

    /// The model of a unit.
    #[cfg(test)]
    pub fn model(&self, unit: &BattleUnit) -> Option<&capsule_model::model::Model> {
        Some(self.forces.model(unit)?.model())
    }

    /// The views this computer shows, by their position, and the part of the screen each of them takes.
    pub fn parts(&self) -> Vec<(usize, ScreenPart)> {
        if self.staging.is_whole() {
            return vec![(0, ScreenPart::WHOLE)];
        }
        let seats = self.seats.all().iter().enumerate();
        seats
            .filter_map(|(view, seat)| Some((view, seat.part?)))
            .collect()
    }

    /// Chooses what the cameras show.
    pub fn show(&mut self, shot: BattleShot) {
        if shot == BattleShot::Units {
            self.battle.celebrate();
        }
        let staged = staged(&self.battle, &self.seats);
        self.staging.show(shot, &staged, &mut self.chance);
    }

    /// Tells whether someone whose face appears is speaking.
    pub const fn set_spoken(&mut self, is_spoken: bool) {
        self.battle.set_spoken(is_spoken);
    }

    /// Lets the units play and the time pass, or not.
    pub const fn set_played(&mut self, is_played: bool) {
        self.battle.set_played(is_played);
    }

    /// Lets a tick pass while the battle stands still: only the cameras of its end move.
    pub fn rest(&mut self) {
        self.pace = BattlePace::Stopped;
        let staged = staged(&self.battle, &self.seats);
        self.staging.advance(&staged, &mut self.chance);
        let looks = self.staging.looks().unwrap_or_else(|| self.seats.looks());
        self.current.turn_to(looks, &mut self.previous);
    }

    /// What the players give for the next tick, their views being where they are now.
    pub fn inputs(&self, controls: &ControlPorts) -> TickInputs {
        self.seats.inputs(controls)
    }

    /// Ends what the cameras show instead of the units, when a player can ask for it.
    pub fn leave_paths(&mut self) {
        self.seats.leave_paths();
    }

    /// Lets what the players already hold in the next tick do nothing until they press it again.
    pub fn forget_presses(&mut self) {
        self.battle.forget_presses();
    }

    /// Runs one tick.
    ///
    /// # Errors
    /// Fails when a script fails.
    pub fn advance(&mut self, inputs: &TickInputs) -> Result<(), BattleViewError> {
        let watching = self.seats.watching();
        if watching < std::mem::replace(&mut self.watching, watching) {
            self.forget_presses();
        }
        self.battle.set_awaited(self.seats.awaited());
        if self.seats.stops_battle() {
            self.pace = BattlePace::Still;
            self.battle.stand_still()?;
        } else {
            self.pace = BattlePace::Running;
            self.advance_battle(inputs)?;
        }
        self.seats.advance(&self.battle, &mut self.chance);
        let staged = staged(&self.battle, &self.seats);
        self.staging.advance(&staged, &mut self.chance);
        let looks = self.staging.looks().unwrap_or_else(|| self.seats.looks());
        let before = Some(&self.current);
        let units = posed_units(&self.battle, &self.forces, self.shadow_light, before);
        let current = Snapshot::after(Some(&self.current), units, looks);
        self.previous = std::mem::replace(&mut self.current, current);
        self.veils = self.next_veils();
        self.stiff_units.watch(&self.battle);
        Ok(())
    }

    /// What the cameras see through, now that they and the units have moved.
    fn next_veils(&self) -> Vec<Veil> {
        let has_own_cameras = self.staging.looks().is_none();
        let looks = self.current.looks.iter().enumerate();
        let veils = looks.map(|(view, look)| {
            let seat = self.seats.all().get(view);
            let seat = seat.filter(|seat| has_own_cameras && seat.path.is_none());
            self.veils.get(view).unwrap_or(&NO_VEIL).next(&VeilRequest {
                rules: &self.camera_definition.veil,
                battle: &self.battle,
                solids: self.stage.solids(),
                look,
                follows: seat.map(|seat| seat.shown),
            })
        });
        veils.collect()
    }

    /// How much a view sees through a projectile, as through its unit when it is a part of it.
    fn projectile_veil(&self, view: usize, projectile: &Projectile) -> PieceVeil {
        let is_part = projectile.definition().is_some_and(|shot| shot.is_body_part);
        let mut units = self.battle.units();
        match units.position(|(id, _)| is_part && id == projectile.owner) {
            Some(index) if self.is_seen_through(view, index) => {
                PieceVeil::SeenThrough(self.camera_definition.veil.units)
            }
            _ => PieceVeil::Nothing,
        }
    }

    /// Whether a view sees through a unit: it hides the one of the view, or nothing can hit it for now.
    fn is_seen_through(&self, view: usize, index: usize) -> bool {
        let Some((id, unit)) = self.battle.units().nth(index) else {
            return false;
        };
        let period = self.camera_definition.veil.blink_ticks.max(1);
        let blinks = unit.state().safe_ticks > 0 && !((self.current.tick + index) / period).is_multiple_of(2);
        blinks || self.veils.get(view).is_some_and(|veil| veil.covers(id))
    }

    fn advance_battle(&mut self, inputs: &TickInputs) -> Result<(), BattleViewError> {
        let seats = &self.seats;
        self.battle
            .set_absent(|unit| seats.is_left(unit, &inputs.controls));
        self.battle.advance(|unit| seats.command(unit, inputs))?;
        self.lights.advance(self.battle.events());
        self.glows.advance(&self.battle);
        Ok(())
    }

    /// What a screen over the battle knows of it.
    pub fn report(&self) -> BattleReport {
        let looks = &self.current.looks;
        let parts = self.parts();
        BattleReport::new(&ReportRequest {
            battle: &self.battle,
            seats: self
                .seats
                .all()
                .iter()
                .enumerate()
                .map(|(position, seat)| {
                    let shown = parts.iter().find(|(view, _)| *view == position);
                    SeenSeat {
                        unit: seat.unit,
                        shown: seat.shown,
                        is_player: seat.control != SeatControl::Nobody,
                        port: seat.control.port(),
                        position: seat.view,
                        view: seat.camera.heading().degrees(),
                        look: shown
                            .and_then(|(view, _)| looks.get(*view))
                            .map(|look| (look.eye, look.focus)),
                        part: shown
                            .map(|(_, part)| *part)
                            .or(seat.part)
                            .unwrap_or(ScreenPart::WHOLE),
                        place: self.place_of(position),
                        field_of_view: self.camera_definition.field_of_view,
                        is_watching: seat.path.as_ref().is_some_and(PathCamera::has_bars),
                    }
                })
                .collect(),
            has_run: self.pace != BattlePace::Stopped,
        })
    }

    /// Position of a view among those this computer shows, or nothing when another one does.
    fn place_of(&self, position: usize) -> Option<usize> {
        let seats = self.seats.all();
        let seat = seats.get(position).filter(|seat| seat.part.is_some())?;
        let is_alone = seats.iter().any(|seat| seat.part.is_none());
        Some(if is_alone { 0 } else { seat.view })
    }

    /// What is heard of the last tick.
    pub fn sounds(&self) -> impl Iterator<Item = UnitRequest> {
        let listener = Listener {
            placement: self.battle.rules().definition().sounds.placement,
            cameras: self
                .parts()
                .into_iter()
                .filter_map(|(view, _)| self.camera(view, 1.0))
                .collect(),
            framing: self.framing,
        };
        let has_run = self.pace != BattlePace::Stopped;
        let sounds = if has_run { self.battle.sounds() } else { &[] };
        let sounds = sounds.iter().filter(|heard| self.speakers.hear(&heard.sound));
        sounds.map(move |heard| {
            let place = heard
                .position
                .map_or_else(SoundPlace::everywhere, |position| listener.place(position));
            UnitRequest {
                unit: heard.unit.map(UnitId::index),
                place,
                near_place: heard
                    .position
                    .filter(|_| self.is_shown_here(heard.unit))
                    .map_or(place, |position| listener.near_place(position)),
                speaker: heard
                    .unit
                    .and_then(|unit| self.battle.unit(unit))
                    .map(|unit| self.speakers.of(unit))
                    .unwrap_or_default(),
                sound: heard.sound.clone(),
            }
        })
    }

    /// Whether a unit has a view that this computer shows.
    fn is_shown_here(&self, unit: Option<UnitId>) -> bool {
        let mut seats = self.seats.all().iter().filter(|seat| seat.part.is_some());
        seats.any(|seat| Some(seat.unit) == unit)
    }

    /// What the controllers of the players do because of the last tick, until the battle has an outcome.
    pub fn rumbles(&self) -> impl Iterator<Item = RumbleOrder> {
        let has_run = self.pace != BattlePace::Stopped;
        let goes_on = has_run && self.battle.outcome().is_none() && !self.staging.is_unplayed();
        let events = if goes_on { self.battle.events() } else { &[] };
        events
            .iter()
            .filter_map(|event| match event {
                BattleEvent::Rumbled { unit, pattern } => Some((*unit, usize::try_from(*pattern).ok()?)),
                _ => None,
            })
            .flat_map(|(unit, pattern)| {
                let seats = self.seats.all().iter().filter(move |seat| seat.unit == unit);
                let ports = seats.flat_map(|seat| seat.control.ports());
                ports.map(move |port| RumbleOrder::Start { port, pattern })
            })
    }

    /// An occasion to speak for the unit at some position, unless it has to be silent.
    pub fn speech(&self, position: usize, occasion: String, variant: Option<usize>) -> Option<SpeechRequest> {
        let (id, unit) = self.battle.units().nth(position)?;
        let is_silent = self.battle.outcome().is_some() || self.battle.is_silent(id);
        (!is_silent).then(|| SpeechRequest {
            unit: position,
            speaker: self.speakers.of(unit),
            occasion,
            variant,
        })
    }

    /// The camera of a view between the last two ticks, `share` going from 0 to 1.
    pub fn camera(&self, view: usize, share: f32) -> Option<CameraView> {
        self.seats.all().get(view)?;
        let to = self.current.looks.get(view)?;
        let from = self.previous.looks.get(view).unwrap_or(to);
        let lens = Lens {
            shape: LensShape::Perspective {
                field_of_view: self.camera_definition.field_of_view,
            },
            near: self.camera_definition.near,
            far: self.camera_definition.far,
        };
        Some(from.towards(to, share, lens))
    }

    /// A flame of a jet at its place.
    fn flame(&self, picture: &PictureReference, placement: Affine3A) -> Option<SceneInstance<'_>> {
        self.forces.piece(picture, &PieceLook::at(placement))
    }

    /// What draws the trails of the weapons of a unit, `base` being its first joint.
    fn trails<'a>(&'a self, unit: Option<&'a BattleUnit>, base: Affine3A) -> TrailPainter<'a> {
        TrailPainter {
            rules: &self.battle.rules().definition().trails,
            ribbons: &self.pictures.trails,
            colour: unit.map(|unit| unit.spawn().colour.as_str()),
            team: unit.map_or(0, |unit| unit.spawn().team),
            base,
        }
    }

    /// The battle between the last two ticks as the camera of a view sees it, `share` going from 0 to 1.
    pub fn scene(&self, view: usize, camera: CameraView, share: f32) -> Scene<'_> {
        // Nothing is on its way between two ticks of a battle that stands still.
        let share = if self.pace == BattlePace::Running {
            share
        } else {
            1.0
        };
        let veil_rules = &self.camera_definition.veil;
        let veil = self.veils.get(view).unwrap_or(&NO_VEIL);
        // Only the units are shown while they show what they do.
        let has_stage = !self.battle.stands_still();
        let mut instances = Vec::new();
        if has_stage {
            instances.extend(self.stage.instances(camera.eye, veil, veil_rules.decor));
            instances.extend(self.obstacles.instances(&self.battle, veil, share));
        }
        let painter = EffectPainter {
            battle: &self.battle,
            forces: &self.forces,
            pictures: &self.pictures,
        };
        let to_camera = Affine3A::from_mat4(camera.view());
        for (index, mut posed) in self.previous.units_towards(&self.current, share) {
            let Some((id, unit)) = self.battle.units().nth(index) else {
                continue;
            };
            let Some(model) = self.forces.model(unit) else {
                continue;
            };
            for &held in &posed.facing_parts {
                posed.pose.face_camera(&model.model().skeleton, held, &to_camera);
            }
            let veil = self.is_seen_through(view, index).then_some(veil_rules.units);
            let opacity = posed.opacity.or(veil);
            instances.extend(model.posed(&posed, opacity, self.glows.colour(id, share)));
            let flames = posed.flames.iter();
            instances.extend(flames.filter_map(|flame| self.flame(&flame.picture, flame.placement)));
            let base = posed.pose.in_slot(0).unwrap_or(Affine3A::IDENTITY);
            let trail_painter = self.trails(Some(unit), base);
            let trails = unit.trails(share);
            instances.extend(trails.filter_map(|(trail, places)| trail_painter.ribbon(trail, &places)));
            if has_stage {
                instances.extend(posed.shadows.iter().filter_map(|shadow| painter.shadow(shadow)));
            }
        }
        for afterglow in self.battle.afterglows() {
            let owner = self.battle.unit(afterglow.owner);
            instances.extend(afterglow.pieces(share).flat_map(|shown| {
                let look = PieceLook {
                    frame: shown.piece.moment(afterglow.team) + shown.played,
                    opacity: shown.opacity,
                    repeats: shown.piece.frame_rate > 0.0,
                    ..PieceLook::at(shown.seen_from(camera.eye))
                };
                self.forces.projectile_piece(&shown, owner, &look)
            }));
        }
        for projectile in self.battle.projectiles() {
            let of_team = projectile.team() as f32;
            let veil = self.projectile_veil(view, projectile);
            let look = |frame, placement, opacity| PieceLook {
                frame,
                shape: None,
                opacity,
                glow: projectile.glow(share),
                veil,
                ..PieceLook::at(placement)
            };
            let model = projectile.definition().and_then(|shot| shot.model.as_ref());
            if let Some(model) = model.and_then(|model| self.forces.models.get(model)) {
                instances.push(model.at_rest(projectile.placement_between(share)));
            }
            for shown in projectile.pieces(share).chain(projectile.link_ends(share)) {
                let owner = self.battle.unit(projectile.owner);
                let look = PieceLook {
                    repeats: shown.piece.frame_rate > 0.0,
                    ..look(
                        shown
                            .moment
                            .unwrap_or_else(|| shown.piece.moment(projectile.team()))
                            + shown.played,
                        shown.seen_from(camera.eye),
                        shown.opacity,
                    )
                };
                instances.extend(self.forces.projectile_piece(&shown, owner, &look));
            }
            let flames = projectile.flames(share);
            instances.extend(flames.filter_map(|(flame, placement)| self.flame(&flame.picture, placement)));
            let trails = self.trails(self.battle.unit(projectile.owner), Affine3A::IDENTITY);
            let left = projectile.trails(share);
            instances.extend(left.filter_map(|(trail, places)| trails.ribbon(trail, &places)));
            if let Some((beam, placement)) = projectile.beam(share) {
                let look = look(of_team, placement, projectile.opacity(share));
                instances.extend(self.forces.piece(&beam.picture, &look));
            }
            if let Some((link, stretches)) = projectile.link(share) {
                instances.extend(
                    stretches.into_iter().flat_map(|placement| {
                        self.forces.piece(&link.picture, &look(of_team, placement, 1.0))
                    }),
                );
            }
        }
        instances.extend(painter.effects(&camera, share));
        instances.extend(self.stage.underside(veil, veil_rules.decor).filter(|_| has_stage));
        Scene {
            camera,
            lighting: self.lights.lighting(share),
            instances,
            translucent_order: TranslucentOrder::FarthestFirst,
            fog: self.stage.fog(),
            background: Some(Vec3::ZERO),
            shade: None,
            is_negative: self.battle.time_is_stopped()
                && self.battle.rules().definition().time_stop.is_negative,
        }
    }
}

/// The battle, as the cameras of its end see it.
fn staged<'a>(battle: &'a Battle, seats: &'a BattleSeats) -> StagedBattle<'a> {
    StagedBattle {
        battle,
        rig: seats.rig(),
        units: seats.all().iter().map(|seat| seat.unit).collect(),
    }
}

fn unknown(kind: DefinitionKind, id: &DefinitionId) -> BattleViewError {
    BattleViewError::UnknownDefinition {
        key: DefinitionKey { kind, id: id.clone() },
    }
}

fn start_battle(
    library: &ContentLibrary,
    rules: &DefinitionId,
    stage: &StageDefinition,
) -> Result<Battle, BattleViewError> {
    let rules = BattleRules::compile(library, rules)?;
    let arena = Arena::load(&library.assets, stage, rules.definition().into())?;
    Ok(Battle::new(rules, arena))
}

/// Lets the machine play the borgs of the players, whose own skill means nothing in a plan.
fn leave_to_machine(plan: &mut BattlePlan, skill: u32) {
    for team in &mut plan.teams {
        team.only_players_cost = false;
        for commander in team.commanders.iter_mut().filter(|commander| commander.is_player) {
            commander.is_player = false;
            commander.skill = skill;
        }
    }
}

/// Who has each borg that starts the battle, in the order of the battle.
fn seat_orders(plan: &BattlePlan) -> Vec<SeatOrder> {
    let commanders = plan.teams.iter().flat_map(|team| &team.commanders);
    let commanders = commanders.filter(|commander| !commander.squad.is_empty());
    let orders = commanders.map(|commander| SeatOrder {
        control: if commander.is_player {
            SeatControl::from(commander.port)
        } else {
            SeatControl::Nobody
        },
        view: commander.view,
    });
    orders.collect()
}

/// The units as they are now, `light` stretching their shadows and `before` being what the battle looked like a tick before.
fn posed_units(
    battle: &Battle,
    forces: &LoadedForces,
    light: Vec3,
    before: Option<&Snapshot>,
) -> Vec<PosedUnit> {
    let caster = ShadowCaster {
        rules: &battle.rules().definition().shadows,
        battle,
        light,
    };
    let units = battle.units().enumerate().map(|(index, (id, unit))| {
        PosedUnit::new(PosedUnitRequest {
            unit,
            model: forces.model(unit).map(AsRef::as_ref),
            shadows: caster.of(id, unit),
            before: before.and_then(|before| before.units.get(index)),
            tick: Snapshot::tick_after(before),
        })
    });
    units.collect()
}
