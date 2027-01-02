//! Read the resolved plan before deployment, so loading can overlap the
//! original briefing. Neither drawing nor waiting advances the simulation.
use super::*;
use crate::render::Terrain;
use crate::{
    audio::Audio,
    game::Match,
    render::{
        letters::Letters,
        screen::{self, ASPECT, Pieces},
    },
};
use capsule_content::definition::battle::{BattlePlan, WaveAct, WaveSource};
use capsule_content::definition::common::DefinitionId;
use glam::{
    Affine3A, Vec3,
    camera::rh::{proj::opengl, view},
};
use serde::Deserialize;

#[derive(Deserialize)]
struct Layout {
    patience: u32,
    fade: u32,
    field_of_view: f32,
    stage: Stage,
    campaign: Campaign,
    players: Players,
    sounds: Sounds,
}
#[derive(Deserialize)]
struct Sounds {
    open: i64,
    burst: i64,
}
#[derive(Deserialize)]
struct Stage {
    eye: [f32; 3],
    focus: [f32; 3],
    field_of_view: f32,
    sky: usize,
}
#[derive(Deserialize)]
struct Campaign {
    teams: Vec<Vec<[f32; 2]>>,
    force_shift: [f32; 2],
}
#[derive(Deserialize)]
struct Players {
    disks: Vec<Vec<[f32; 2]>>,
    signs: Vec<Vec<[f32; 2]>>,
    forces: Vec<Vec<[f32; 2]>>,
    names: Vec<Vec<[f32; 2]>>,
}

struct Slider {
    id: usize,
    look: usize,
    base: Vec3,
    far: f32,
    miniature: bool,
}
impl Slider {
    fn position(&self, left: f32) -> Vec3 {
        self.base + Vec3::X * (self.far * left)
    }
}
pub(super) struct Intro {
    layout: Layout,
    art: Pieces,
    icons: Pieces,
    sliders: Vec<Slider>,
    round: Option<usize>,
    name: Option<(Letters, [f32; 2])>,
    rays: Vec<Ray>,
    places: Vec<Affine3A>,
    random: u32,
}
struct Ray {
    pos: Vec3,
    speed: Vec3,
    gain: Vec3,
    length: f32,
}

fn draw(random: &mut u32) -> usize {
    *random = random.wrapping_mul(1664525).wrapping_add(1013904223);
    (*random >> 16) as usize
}

fn at(x: f32, y: f32, z: f32) -> Affine3A {
    Affine3A::from_translation(Vec3::new(x, y, z))
}
fn turn(angle: f32) -> Affine3A {
    Affine3A::from_rotation_z(angle.to_radians())
}
fn scale(size: f32) -> Affine3A {
    Affine3A::from_scale(Vec3::new(size, size, 1.))
}

pub(super) enum Next {
    Battle(u32),
    Title,
    Quit,
}

#[derive(Debug, PartialEq)]
struct Seat {
    team: usize,
    player: bool,
    commander: Option<DefinitionId>,
    icons: Vec<Option<usize>>,
}

impl Seat {
    // USA 8019B4B8: in Story only player-controlled seats show reserves.
    // The entries already passed the GF test when the plan was assembled.
    fn shown(&self, story: bool) -> &[Option<usize>] {
        let limit = if story && !self.player { 1 } else { 30 };
        &self.icons[..self.icons.len().min(limit)]
    }
}

const MINIATURE_SCALE: f32 = 0.4;

// 8019B718 concatenates the row translation with the scaled parent.
// The column offset is added to the resulting matrix *after* that.
fn miniature(force: [f32; 2], side: f32, count: usize, index: usize) -> Vec3 {
    let row = (index / 5) as f32;
    let first = (count.min(5) - 1) as f32 * 10.375;
    let x = MINIATURE_SCALE * (first - row * 18.95) - (index % 5) as f32 * 20.75;
    Vec3::new(
        force[0] + side * x,
        force[1] + MINIATURE_SCALE * row * 15.32,
        -302. - row,
    )
}

// Same order and admission limits as battle_first_units in battle_plan.rhai.
// Group selection has already happened, once, in begin_deployment.
fn lineup(game: &Game, plan: &BattlePlan, limit: usize) -> Vec<Seat> {
    let icon = |id: &DefinitionId| game.index.icons.get(id).copied();
    let mut seats = Vec::new();
    let mut counts = vec![(0u32, 0u32); plan.teams.len()];
    let mut tracks = 0;
    for (team, side) in plan.teams.iter().enumerate() {
        tracks = tracks.max(side.waves.len());
        for c in side.commanders.iter().filter(|c| !c.squad.is_empty()) {
            seats.push(Seat {
                team,
                player: c.is_player,
                commander: c.commander.clone(),
                icons: c.squad.iter().map(|member| icon(&member.borg)).collect(),
            });
            counts[team].0 += 1;
        }
    }
    for track in 0..tracks {
        for (team, side) in plan.teams.iter().enumerate() {
            let Some(steps) = side.waves.get(track) else {
                continue;
            };
            let (ordinary, special) = &mut counts[team];
            for step in steps {
                if step.delay != 0
                    || step.wait != 0
                    || *ordinary > step.most_units
                    || *special > step.most_special
                    || matches!(step.act, WaveAct::Repeat { .. })
                {
                    break;
                }
                if let WaveAct::Send(unit) = &step.act {
                    if seats.len() >= limit {
                        return seats;
                    }
                    let WaveSource::Borg(borg) = &unit.source else {
                        continue;
                    };
                    seats.push(Seat {
                        team,
                        player: false,
                        commander: unit.commander.clone(),
                        icons: vec![icon(borg)],
                    });
                    if unit.is_special {
                        *special += 1;
                    } else {
                        *ordinary += 1;
                    }
                }
            }
        }
    }
    seats
}

fn deployed(scene: &Match) -> Vec<Seat> {
    scene
        .battle
        .units()
        .map(|(id, unit)| {
            let spawn = unit.spawn();
            Seat {
                team: spawn.team,
                player: spawn.mind.is_none(),
                commander: spawn.commander.clone(),
                icons: std::iter::once(spawn)
                    .chain(scene.battle.waiting(id))
                    .map(|member| member.profile.borg.icon.as_ref().map(|p| p.piece))
                    .collect(),
            }
        })
        .collect()
}

fn force_label(game: &Game, name: Option<&str>) -> Result<Option<Letters>> {
    let Some(name) = name.filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    let lib = &game.library;
    let Some(palette) = lib.palettes.values().next() else {
        return Ok(None);
    };
    let file: capsule_model::text::TextFile = lib.assets.decode(
        &capsule_content::asset::AssetReference::whole("msg00.mdt".to_owned().try_into()?),
    )?;
    Ok(Some(Letters::new(
        &file,
        palette,
        &file.write(name),
        lib.letter_width,
        2,
    )))
}

/// The USA game queues fighters after installing the stage and VS objects.
/// Keep the GL context here; the worker owns all mutable simulation data.
pub(super) fn load_battle<'a>(
    game: &'a Game,
    plan: BattlePlan,
    seed: u64,
    choice: Selection,
    force: Option<&str>,
    levels: crate::audio::Cue,
    pad: &mut Pad,
    ui: &mut Ui,
) -> Result<Option<(Match, World, Audio<'a>)>> {
    use std::sync::atomic::{AtomicBool, Ordering};
    let lib = &game.library;
    let mission = choice.mission.map(|i| &lib.missions[&game.missions[i]].battle);
    let music = plan.music;
    let started = micros();
    let cancelled = AtomicBool::new(false);
    let running = || !cancelled.load(Ordering::Relaxed);
    let result = std::thread::scope(|scope| {
        let load_sound = || crate::audio::Prepared::load(lib, Some(5));
        let sound = std::thread::Builder::new()
            .stack_size(2 << 20)
            .spawn_scoped(scope, load_sound);
        let (mut start, (seats, art)) = game.begin_deployment(
            plan,
            seed,
            true,
            || true,
            |plan, limit| {
                let seats = lineup(game, plan, limit);
                let selected = icons_for(&seats, choice);
                let art = std::thread::Builder::new()
                    .stack_size(2 << 20)
                    .spawn_scoped(scope, move || Intro::prepare_art(game, &selected));
                (seats, art)
            },
        )?;
        let terrain = Terrain::briefing(&mut start, lib)?;
        let art = match art {
            Ok(worker) => worker
                .join()
                .map_err(|_| anyhow::anyhow!("VS art loader failed"))?,
            Err(_) => Intro::prepare_art(game, &icons_for(&seats, choice)),
        };
        let worker =
            std::thread::Builder::new()
                .stack_size(4 << 20)
                .spawn_scoped(scope, move || -> Result<_> {
                    let scene = game.deploy_fighters(start, None, running)?;
                    ensure!(running(), "Battle load cancelled");
                    crate::game::check_memory()?;
                    let effects = crate::render::Effects::prepare_opening(lib, scene.battle.rules())?;
                    Ok((scene, effects))
                })?;
        let name = force_label(game, force).unwrap_or_else(|e| {
            checkpoint!("Force lettering unavailable: {e:#}");
            None
        });
        let mut intro = art
            .and_then(|art| Intro::assemble(game, seats, choice, name, art))
            .inspect_err(|e| checkpoint!("Battle introduction unavailable: {e:#}"))
            .ok();
        let mut audio = match sound {
            Ok(worker) => worker
                .join()
                .map_err(|_| anyhow::anyhow!("Audio loader failed"))?,
            Err(_) => load_sound(),
        }
        .with_cue(levels)
        .start(lib);
        let mut time = Timing::default();
        checkpoint!(
            "VS start: {} us after request, fighter loader active={}",
            micros() - started,
            !worker.is_finished()
        );
        let showing = intro.is_some();
        let mut refresh = |terrain: &Terrain, _phase: &'static str| -> Result<()> {
            if let Some(intro) = &mut intro {
                #[cfg(vita_debugger)]
                {
                    time.phase = _phase;
                }
                if intro
                    .step(terrain, pad, ui, &mut audio, false, &mut time, false)?
                    .is_some()
                {
                    cancelled.store(true, Ordering::Relaxed);
                    anyhow::bail!("Battle load cancelled");
                }
            } else {
                std::thread::yield_now();
            }
            Ok(())
        };
        if showing {
            while !worker.is_finished() {
                refresh(&terrain, "fighters")?;
            }
        }
        let (mut scene, effects) = worker
            .join()
            .map_err(|_| anyhow::anyhow!("Fighter loader failed"))??;
        checkpoint!("VS fighter data ready: {} us after request", micros() - started);
        let mut world = World::with_terrain(&mut scene, lib, terrain, effects, |t| {
            refresh(t, "opening upload")
        })?;
        // The fighter bitmaps have now been released. Stream the match
        // track and Story clips while the display uploads reserves and HUD.
        let load_tracks = || {
            (
                music.and_then(|n| crate::audio::battle_music(lib, n)),
                mission.map(|m| crate::audio::waves::Waves::mission(lib, m)),
            )
        };
        let tracks = std::thread::Builder::new()
            .stack_size(2 << 20)
            .spawn_scoped(scope, load_tracks);
        world.finish_briefing(&mut scene, lib, &mut refresh)?;
        let (track, waves) = match tracks {
            Ok(worker) => {
                while showing && !worker.is_finished() {
                    refresh(&world.terrain, "sound")?;
                }
                worker
                    .join()
                    .map_err(|_| anyhow::anyhow!("Battle audio loader failed"))?
            }
            Err(_) => load_tracks(),
        };
        audio.set_mission(waves);
        crate::game::check_memory()?;
        if let Some(plan) = mission {
            world.prepare_faces(lib, plan, &scene.battle);
            if let Some(show) = audio.burst() {
                world.prepare_burst(lib, plan, &scene.battle, show);
            }
        }
        world.prepare_names(&scene, lib, mission, None);
        #[cfg(vita_debugger)]
        {
            time.phase = "ready";
        }
        checkpoint!(
            "VS assets ready: tick {}, {} us after request",
            time.tick,
            micros() - started
        );
        let icons = if let Some(mut intro) = intro {
            loop {
                match intro.step(&world.terrain, pad, ui, &mut audio, false, &mut time, true)? {
                    None => (),
                    Some(Next::Battle(_)) => break,
                    Some(_) => return Ok(None),
                }
            }
            Some(intro.into_icons())
        } else {
            audio.fade();
            None
        };
        world.prepare_reserves(&scene, lib, icons)?;
        if let Some(number) = music {
            audio.start_battle_music(number, track);
        }
        checkpoint!(
            "VS complete: tick {}, {} us after request",
            time.tick,
            micros() - started
        );
        #[cfg(vita_debugger)]
        if showing {
            checkpoint!(
                "VS timings: first={} us slide={} us worst_gap={} us at tick {} minimum_heap={} MiB phase={}",
                time.first - started,
                time.slide - time.first,
                time.worst_gap,
                time.worst_tick,
                time.minimum_heap,
                time.worst_phase
            );
        }
        Ok(Some((scene, world, audio)))
    });
    if running() { result } else { Ok(None) }
}

fn icons_for(seats: &[Seat], choice: Selection) -> std::collections::BTreeSet<usize> {
    seats
        .iter()
        .flat_map(|s| s.shown(choice.mission.is_some()))
        .flatten()
        .copied()
        .collect()
}

impl Intro {
    pub fn load(game: &Game, scene: &Match, choice: Selection, name: Option<Letters>) -> Result<Self> {
        Self::from_seats(game, deployed(scene), choice, name)
    }

    fn from_seats(game: &Game, seats: Vec<Seat>, choice: Selection, name: Option<Letters>) -> Result<Self> {
        let art = Self::prepare_art(game, &icons_for(&seats, choice))?;
        Self::assemble(game, seats, choice, name, art)
    }

    fn assemble(
        game: &Game,
        seats: Vec<Seat>,
        choice: Selection,
        name: Option<Letters>,
        (mut art, mut icons): (Pieces, Pieces),
    ) -> Result<Self> {
        let lib = &game.library;
        let layout: Layout = toml::Value::Table(game.table("battle_opening")?.values.clone()).try_into()?;
        let mission = choice.mission.is_some();
        let mut sliders = Vec::new();
        let mut ordinal = [0usize; 2];
        let mut name_at = None;
        for seat in seats {
            let team = seat.team;
            if team >= 2 {
                continue;
            }
            let rank = ordinal[team];
            ordinal[team] += 1;
            let side = if team == 0 { 1. } else { -1. };
            let player = seat.player && team == 0;
            let commander = seat
                .commander
                .as_ref()
                .and_then(|id| lib.commanders.get(id))
                .and_then(|d| d.number)
                .filter(|&n| (1..=13).contains(&n));
            let mut add = |piece, look, pos: [f32; 2], depth: f32, far: f32, miniature| {
                sliders.push(Slider {
                    id: piece,
                    look,
                    base: Vec3::new(pos[0], pos[1], depth),
                    far: -far * side,
                    miniature,
                });
            };
            let force = if mission {
                let Some(&pos) = layout.campaign.teams[team].get(rank) else {
                    continue;
                };
                add(if player { 22 } else { 24 + team }, 0, pos, -308., 200., false);
                if let Some(n) = commander {
                    add(
                        26,
                        n as usize,
                        [pos[0] + side * 8.7914, pos[1] - 5.0826],
                        -299.75,
                        70.,
                        false,
                    );
                }
                let mut force = pos;
                if player {
                    name_at = Some(pos);
                    force[0] += layout.campaign.force_shift[0];
                    force[1] += layout.campaign.force_shift[1];
                }
                force
            } else {
                let Some(&pos) = layout.players.disks[team].get(rank) else {
                    continue;
                };
                add(22 + team, 0, pos, -308., 200., false);
                add(
                    if player { 4 } else { 15 },
                    0,
                    layout.players.signs[team][rank],
                    -299.75,
                    70.,
                    false,
                );
                if player {
                    name_at = Some(layout.players.names[team][rank]);
                }
                layout.players.forces[team][rank]
            };
            let squad = seat.shown(mission);
            for (i, member) in squad.iter().enumerate() {
                let Some(icon) = member else {
                    continue;
                };
                let pos = miniature(force, side, squad.len(), i);
                add(*icon, 0, [pos.x, pos.y], pos.z, MINIATURE_SCALE * 200., true);
            }
        }
        let name = name.zip(name_at);
        art.upload();
        icons.upload();
        sliders.sort_by(|a, b| a.base.z.total_cmp(&b.base.z));
        let round = choice.challenge.map(|(_, r)| r + 1);
        checkpoint!(
            "Battle introduction: sides {ordinal:?}, {} sprites",
            sliders.len()
        );
        Ok(Self {
            layout,
            art,
            icons,
            sliders,
            round,
            name,
            rays: vec![],
            places: vec![],
            random: 1,
        })
    }
    fn prepare_art(game: &Game, selected: &std::collections::BTreeSet<usize>) -> Result<(Pieces, Pieces)> {
        let frames = |i| match i {
            1 => 10,
            14 => 8,
            16 | 17 => 59,
            26 => 14,
            0 | 2..=7 | 15 | 18..=25 => 1,
            _ => 0,
        };
        let mut file = screen::menu_scene(&game.library, "brif00_mdl.arc", 26, frames)?;
        // The border and drop shadow are behind the painted letters.
        // Keep other mesh indices stable for animation tracks.
        let letters = file
            .model
            .meshes
            .iter()
            .position(|m| m.part == 2)
            .context("VS title")?;
        let count = file.model.meshes[letters..]
            .iter()
            .take_while(|m| m.part == 2)
            .count();
        file.model.meshes[letters..letters + count].sort_by(|a, b| {
            let z = |m: &capsule_model::mesh::Mesh| m.vertices.first().map_or(0., |v| v.position.z);
            z(a).total_cmp(&z(b))
        });
        let art = Pieces::prepare(file, frames);
        Ok((art, Pieces::prepare_miniatures(&game.library, selected)?))
    }
    fn move_rays(&mut self, camera: glam::Mat4) {
        for _ in 0..4 {
            let life = [160., 160., 120., 120., 100., 80., 60., 60.][draw(&mut self.random) % 8];
            let speed = [100., 180.][draw(&mut self.random) % 2] / life;
            let angle = (draw(&mut self.random) % 128) as f32 * std::f32::consts::TAU / 128.;
            let step = Vec3::new(angle.cos() * speed, angle.sin() * speed, 800. / life);
            self.rays.push(Ray {
                pos: Vec3::new(0., 0., -800.),
                speed: step,
                gain: step.with_z(0.) * (8. / life),
                length: 120. / life,
            });
        }
        self.places.clear();
        self.rays.retain_mut(|ray| {
            ray.pos += ray.speed;
            ray.speed += ray.gain;
            if ray.pos.z >= -1. {
                return false;
            }
            if ray.pos.x.abs() > -ray.pos.z || ray.pos.y.abs() > -ray.pos.z * 0.65 {
                return false;
            }
            let y = ray.speed.normalize_or_zero();
            let x = y.cross(-ray.pos).normalize_or_zero();
            self.places.push(Affine3A::from_cols(
                (x * 0.1).into(),
                (y * ray.length).into(),
                x.cross(y).into(),
                ray.pos.into(),
            ));
            true
        });
        self.art.copies(19, &self.places, camera);
    }
    pub fn into_icons(self) -> Pieces {
        self.icons
    }
    fn draw(&mut self, world: &Terrain, tick: u32) {
        let t = tick as f32;
        let fov = self.layout.field_of_view.to_radians();
        let background = opengl::perspective(fov, 4. / 3., 1., 5000.);
        let camera = opengl::perspective(fov, ASPECT, 1., 5000.);
        self.art.draw(18, 0, at(0., 0., -3161.), background, false);
        for (i, speed) in [(16, 0.703125), (17, -0.87890625)] {
            self.art.draw(
                i,
                (tick / 10 % 59) as usize,
                at(0., 0., -1675.) * turn(speed * t),
                background,
                false,
            );
        }
        self.art.draw(
            21,
            0,
            at(0., 0., -400.) * turn(t * 5.998535) * scale(if tick & 2 == 0 { 1. } else { 0.8 }),
            background,
            false,
        );
        let age = (tick % 8) as usize;
        if tick >= 8 {
            let sizes = [1., 0., -1.5, -1., -0.5, -1.25, -2., -1.5];
            let y = sizes[age];
            let a = (tick / 8) as f32;
            let place = at(0., 0., -400.)
                * turn(a * 146.25)
                * Affine3A::from_rotation_x((a * 78.75).to_radians())
                * Affine3A::from_scale(Vec3::new(0.5 + age as f32 * 0.05, y, y.abs()));
            self.art.draw(20, 0, place, background, false);
        }
        self.move_rays(background);
        let stage = &self.layout.stage;
        let overview = opengl::perspective(stage.field_of_view.to_radians(), ASPECT, 80., 100000.)
            * view::look_at_mat4(stage.eye.into(), stage.focus.into(), Vec3::Y);
        world.overview(overview, stage.sky);
        let left = (1. - t / 15.).max(0.);
        if tick > 20 {
            self.art.draw(
                3,
                0,
                at(0., 0., -301.) * scale(((t - 20.) / 10.).min(1.)),
                camera,
                false,
            );
        }
        for slider in &self.sliders {
            let place = Affine3A::from_translation(slider.position(left));
            if slider.miniature {
                self.icons
                    .draw(slider.id, 0, place * scale(MINIATURE_SCALE), camera, false);
            } else {
                self.art.draw(slider.id, slider.look, place, camera, false);
            }
        }
        if let Some(n) = self.round {
            let depth = -300. + 115. * left;
            let x = -127.848 + depth * (ASPECT - 4. / 3.) * (fov / 2.).tan();
            self.art.draw(0, 0, at(x, 90.0291, depth), camera, false);
            for (i, digit) in n.to_string().bytes().enumerate() {
                self.art.draw(
                    1,
                    (digit - b'0') as usize,
                    at(x + 31.2142 + i as f32 * 10.913, 89.879, depth + 0.25),
                    camera,
                    false,
                );
            }
        }
        if let Some((letters, [x, y])) = &self.name {
            let point = Vec3::new(x - 200. * left, *y, -301.);
            self.art.draw(
                14,
                (tick / 30 % 8) as usize,
                Affine3A::from_translation(point),
                camera,
                false,
            );
            let p = camera.project_point3(point);
            letters.draw(
                usize::MAX,
                [480. * (1. + p.x) - 106., 272. * (1. - p.y) - 14.],
                1.13,
                23.8,
            );
        }
        // The name strip sits at -301, behind the VS letters at -300.
        let shake = if (11..20).contains(&tick) && (20 - tick) & 2 != 0 {
            0.9
        } else {
            1.
        };
        self.art.draw(
            2,
            0,
            at(0., 0., -75. - 225. * (t / 10.).min(1.)) * scale(shake),
            camera,
            false,
        );
    }
    pub fn show(
        &mut self,
        world: &World,
        pad: &mut Pad,
        ui: &mut Ui,
        audio: &mut Audio<'_>,
        watched: bool,
    ) -> Result<Next> {
        let mut time = Timing::default();
        loop {
            if let Some(next) = self.step(&world.terrain, pad, ui, audio, watched, &mut time, true)? {
                return Ok(next);
            }
        }
    }
    fn step(
        &mut self,
        terrain: &Terrain,
        pad: &mut Pad,
        ui: &mut Ui,
        audio: &mut Audio<'_>,
        watched: bool,
        time: &mut Timing,
        ready: bool,
    ) -> Result<Option<Next>> {
        let fade = self.layout.fade;
        if time.tick == 0 {
            audio.sound(self.layout.sounds.open);
        }
        pad.read();
        if pad.pressed & QUIT != 0 {
            return Ok(Some(Next::Quit));
        }
        if watched && pad.pressed & START != 0 {
            return Ok(Some(Next::Title));
        }
        let skip =
            !watched && pad.pressed & (CROSS | CIRCLE | SQUARE | TRIANGLE | START | L | R | SELECT) != 0;
        if time.advance(skip, ready, self.layout.patience) {
            checkpoint!("VS fade out: tick {}, skipped={}", time.tick, time.skip);
            audio.fade_ticks(fade);
        }
        let tick = time.tick;
        if tick == 20 {
            audio.sound(self.layout.sounds.burst);
        }
        ui.begin();
        self.draw(terrain, tick);
        let dark = fade
            .saturating_sub(tick)
            .max(time.leaving.map_or(0, |start| tick - start));
        ui.overlay([0, 0, 0, (dark * 255 / fade) as u8]);
        #[cfg(all(feature = "preview", not(target_os = "vita")))]
        if matches!(tick, 12 | 35 | 90 | 175)
            && matches!(
                std::env::var("CAPSULE_CAPTURE").as_deref(),
                Ok("versus" | "force_battle" | "challenge" | "demo" | "demo_skip")
            )
        {
            screenshot(ui, &format!("versus-{tick}.ppm"))?;
        }
        ui.finish();
        #[cfg(vita_debugger)]
        time.sample();
        if time.leaving.is_some() && dark >= fade {
            pad.consume_held();
            return Ok(Some(Next::Battle(tick)));
        }
        Ok(None)
    }
}

#[derive(Default)]
struct Timing {
    #[cfg(vita_debugger)]
    phase: &'static str,
    #[cfg(vita_debugger)]
    worst_phase: &'static str,
    tick: u32,
    skip: bool,
    leaving: Option<u32>,
    #[cfg(vita_debugger)]
    first: u64,
    #[cfg(vita_debugger)]
    slide: u64,
    #[cfg(vita_debugger)]
    previous: u64,
    #[cfg(vita_debugger)]
    worst_gap: u64,
    #[cfg(vita_debugger)]
    worst_tick: u32,
    #[cfg(vita_debugger)]
    minimum_heap: u32,
}

impl Timing {
    #[cfg(vita_debugger)]
    fn sample(&mut self) {
        let now = micros();
        let heap = crate::diagnostics::heap_mb();
        if self.tick == 1 {
            self.first = now;
            self.minimum_heap = heap;
        } else if now - self.previous > self.worst_gap {
            self.worst_gap = now - self.previous;
            self.worst_tick = self.tick;
            self.worst_phase = self.phase;
        }
        if self.tick == 15 {
            self.slide = now;
        }
        self.minimum_heap = self.minimum_heap.min(heap);
        self.previous = now;
    }

    fn advance(&mut self, skip: bool, ready: bool, patience: u32) -> bool {
        self.tick += 1;
        self.skip |= skip;
        // The USA briefing has two independent gates: the file queue and
        // all intro objects. Skipping releases the background timer, not
        // the three ten-tick steps of the VS title.
        if ready && self.leaving.is_none() && self.tick >= 30 && (self.skip || self.tick >= patience) {
            self.leaving = Some(self.tick);
            return true;
        }
        false
    }
}

#[cfg(all(feature = "preview", not(target_os = "vita")))]
fn saved_roster(game: &Game) -> Result<Vec<Seat>> {
    let mut file = crate::campaign::Campaign::new(game, 42)?;
    let stock = &mut file.stock;
    for i in 3..30 {
        stock.units.push(stock.units[i % 3].clone());
        stock.box_ids.insert(0, i);
    }
    stock.forces[0].slots = (0..30).collect();
    stock.forces[19].slots = (0..15).rev().collect();
    let mut setup = crate::game::versus::Setup::new(game, file.versus_file(game)?)?;
    setup.selected = [Some(0), Some(1)];
    let paid = [8, 5];
    setup.energy = [0, 1].map(|side| {
        setup.force(side).unwrap().units[..paid[side]]
            .iter()
            .map(|&id| setup.owned[id].price(side))
            .sum()
    });
    let plan = setup.plan(game, 42)?;
    let seats = lineup(game, &plan, 6);
    let scene = game.deploy(plan, 42, true)?;
    ensure!(seats == deployed(&scene), "Saved force deployment changed");
    let stock = &file.stock;
    for seat in &seats {
        let expected = &stock.forces[seat.team * 19].slots[..paid[seat.team]];
        ensure!(
            seat.shown(false)
                .iter()
                .copied()
                .eq(expected.iter().map(|&id| stock.units[id].icon)),
            "VS must use the affordable prefix in saved order"
        );
    }
    Ok(seats)
}

#[cfg(all(feature = "preview", not(target_os = "vita")))]
pub(super) fn roster_preview(game: &Game, ui: &mut Ui) -> Result<()> {
    let choice = game.defaults();
    let mut scene = game.start(choice, 42)?;
    let world = World::spectator(&mut scene, &game.library)?;
    let pictures: Vec<_> = game.index.icons.values().copied().take(30).collect();
    ensure!(pictures.len() == 30, "Incomplete miniature set");
    for count in [5, 8, 15, 30] {
        let mut seats = deployed(&scene);
        for seat in &mut seats {
            seat.icons = pictures.iter().copied().take(count).map(Some).collect();
        }
        let mut intro = Intro::from_seats(game, seats, choice, force_label(game, Some("Force 1"))?)?;
        ensure!(
            intro.sliders.iter().filter(|s| s.miniature).count() == 2 * count,
            "Missing VS members"
        );
        ui.begin();
        intro.draw(&world.terrain, 90);
        screenshot(ui, &format!("roster-{count}.ppm"))?;
        ui.finish();
    }
    let mut intro = Intro::from_seats(
        game,
        saved_roster(game)?,
        choice,
        force_label(game, Some("Force 1"))?,
    )?;
    ensure!(
        intro.sliders.iter().filter(|s| s.miniature).count() == 13,
        "VS roster visibility"
    );
    ui.begin();
    intro.draw(&world.terrain, 90);
    screenshot(ui, "roster-saved.ppm")?;
    ui.finish();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_nonplayer_story_seats_hide_reserves() {
        let mut seat = Seat {
            team: 1,
            player: false,
            commander: None,
            icons: (0..30).map(Some).collect(),
        };
        assert_eq!(seat.shown(true), &[Some(0)]);
        assert_eq!(seat.shown(false), &seat.icons);
        seat.team = 0;
        assert_eq!(seat.shown(true), &[Some(0)]);
        seat.player = true;
        assert_eq!(seat.shown(true), &seat.icons);
        for side in [1., -1.] {
            let at = |i| miniature([0., 0.], side, 30, i);
            assert!((at(4).x - at(0).x + side * 83.).abs() < 0.001);
            assert!((at(5) - at(0) - Vec3::new(-7.58 * side, 6.128, -1.)).length() < 0.001);
            assert_eq!(at(29).z, -307.);
        }
    }

    #[test]
    fn early_skip_waits_for_title_and_assets_and_only_starts_one_fade() {
        for (skip, ready, expected) in [(1, 1, 30), (2, 121, 121), (0, 10, 180), (0, 235, 235)] {
            let mut time = Timing::default();
            for tick in 1..=expected + 32 {
                assert_eq!(time.advance(tick == skip, tick >= ready, 180), tick == expected);
            }
            assert_eq!(time.leaving, Some(expected));
        }
    }

    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn briefing_seats_match_deployment_including_story_waves() -> Result<()> {
        let disc = std::env::var_os("CAPSULE_DISC").context("disc")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("cache")?;
        let game = Game::load(crate::paths(disc.into(), "../../content"), Path::new(&cache))?;
        saved_roster(&game)?;
        for id in &game.roster {
            let borg = game.index.borg(id)?;
            assert_eq!(game.index.normal_cost(id)?, borg.energy_cost["normal"], "{id}");
            let icon = borg.icon.context("Missing miniature")?;
            assert_eq!(game.index.icons.get(id), Some(&icon.piece), "{id}");
        }
        let mut choices = vec![game.defaults()];
        for index in 0..game.missions.len() {
            choices.push(Selection {
                mission: Some(index),
                ..game.defaults()
            });
        }
        for course in 0..game.table("challenge_rounds")?.rows.len() {
            for round in 0..game.rounds(course)? {
                choices.push(Selection {
                    challenge: Some((course, round)),
                    ..game.defaults()
                });
            }
        }
        for (index, choice) in choices.into_iter().enumerate() {
            let seed = 67643390 + index as u64;
            let plan = game.setup(choice, seed)?;
            let (start, seats) =
                game.begin_deployment(plan, seed, true, || true, |p, limit| lineup(&game, p, limit))?;
            let scene = game.deploy_fighters(start, None, || true)?;
            assert_eq!(seats, deployed(&scene), "choice {index}");
            assert_eq!(scene.timing.ticks, 0);
        }
        Ok(())
    }
}
