//! The pre-battle screen reads the deployed squads. In particular this
//! can't change group draws, consume simulation RNG or advance arrivals.
use super::*;
use crate::{
    audio::Audio,
    game::Match,
    render::{
        letters::Letters,
        screen::{self, ASPECT, Pieces},
    },
};
use capsule_content::asset::AssetReference;
use capsule_model::text::TextFile;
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
    shift: f32,
    icon: bool,
}
impl Slider {
    fn position(&self, left: f32) -> Vec3 {
        self.base + Vec3::X * if left > 0. { self.far * left } else { self.shift }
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

impl Intro {
    pub fn load(game: &Game, scene: &Match, choice: Selection, name: Option<&str>) -> Result<Self> {
        let lib = &game.library;
        let layout: Layout = toml::Value::Table(game.table("battle_opening")?.values.clone()).try_into()?;
        let mission = choice.mission.is_some();
        let mut sliders = Vec::new();
        let mut ordinal = [0usize; 2];
        let mut name_at = None;
        for (id, unit) in scene.battle.units() {
            let spawn = unit.spawn();
            let team = spawn.team;
            if team >= 2 {
                continue;
            }
            let rank = ordinal[team];
            ordinal[team] += 1;
            let side = if team == 0 { 1. } else { -1. };
            let player = spawn.mind.is_none() && team == 0;
            let commander = spawn
                .commander
                .as_ref()
                .and_then(|id| lib.commanders.get(id))
                .and_then(|d| d.number)
                .filter(|&n| (1..=13).contains(&n));
            let mut add = |piece, look, pos: [f32; 2], depth: f32, far: f32, shift: f32, icon: bool| {
                // Hold to the wider edge of the Vita picture.
                let edge = -depth * (ASPECT - 4. / 3.) * (layout.field_of_view.to_radians() / 2.).tan();
                sliders.push(Slider {
                    id: piece,
                    look,
                    base: Vec3::new(pos[0] - edge * side, pos[1], depth),
                    far: -far * side,
                    shift,
                    icon,
                });
            };
            let (force, whole) = if mission {
                let Some(&pos) = layout.campaign.teams[team].get(rank) else {
                    continue;
                };
                let whole = player && commander.is_none();
                add(if whole { 22 } else { 24 + team }, 0, pos, -308., 200., 0., false);
                if let Some(n) = commander {
                    add(
                        26,
                        n as usize,
                        [pos[0] + side * 8.7914, pos[1] - 5.0826],
                        -299.75,
                        70.,
                        0.,
                        false,
                    );
                }
                let mut force = pos;
                if whole {
                    name_at = Some(pos);
                    force[0] += layout.campaign.force_shift[0];
                    force[1] += layout.campaign.force_shift[1];
                }
                (force, whole)
            } else {
                let Some(&pos) = layout.players.disks[team].get(rank) else {
                    continue;
                };
                add(22 + team, 0, pos, -308., 200., 0., false);
                add(
                    if player { 4 } else { 15 },
                    0,
                    layout.players.signs[team][rank],
                    -299.75,
                    70.,
                    0.,
                    false,
                );
                if player {
                    name_at = Some(layout.players.names[team][rank]);
                }
                (layout.players.forces[team][rank], true)
            };
            let squad: Vec<_> = std::iter::once(spawn)
                .chain(scene.battle.waiting(id))
                .take(if whole { 30 } else { 1 })
                .collect();
            let first = (squad.len().min(5) - 1) as f32 * 10.375;
            for (i, member) in squad.iter().enumerate() {
                let Some(icon) = &member.profile.borg.icon else {
                    continue;
                };
                let row = (i / 5) as f32;
                let x = first - row * 18.95 - (i % 5) as f32 * 20.75;
                add(
                    icon.piece,
                    0,
                    [force[0], force[1] + row * 15.32],
                    -302. - row,
                    200.,
                    x * side,
                    true,
                );
            }
        }
        let name = if let Some((text, pos)) = name.filter(|s| !s.is_empty()).zip(name_at) {
            let file: TextFile = lib
                .assets
                .decode(&AssetReference::whole("msg00.mdt".to_owned().try_into()?))?;
            let words = file.write(text);
            let palette = lib.palettes.values().next().context("Name palette")?;
            Some((Letters::new(&file, palette, &words, lib.letter_width, 2), pos))
        } else {
            None
        };
        let mut file = screen::scene(lib, "brif00_mdl.arc")?;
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
        let art = Pieces::new(file, |i| match i {
            1 => 10,
            14 => 8,
            16 | 17 => 23,
            26 => 14,
            0 | 2..=7 | 15 | 18..=25 => 1,
            _ => 0,
        });
        // The demo can already have 32 squad entries in memory here. Decode
        // just the miniatures shown by this lineup, retaining disc piece IDs.
        let selected = sliders.iter().filter(|s| s.icon).map(|s| s.id).collect();
        let asset = AssetReference::whole("unitall_mdl.arc".to_owned().try_into()?);
        let file = capsule_model::scene::SceneFile::archive_pieces(&lib.assets.read(&asset)?, &selected)?;
        checkpoint!(
            "VS miniatures: {} pictures, {} bytes",
            selected.len(),
            file.model.byte_count()
        );
        let icons = Pieces::new(file, |i| usize::from(selected.contains(&i)));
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
    fn draw(&mut self, world: &World, tick: u32) {
        let t = tick as f32;
        let fov = self.layout.field_of_view.to_radians();
        let background = opengl::perspective(fov, 4. / 3., 1., 5000.);
        let camera = opengl::perspective(fov, ASPECT, 1., 5000.);
        self.art.draw(18, 0, at(0., 0., -3161.), background, false);
        for (i, speed) in [(16, 0.703125), (17, -0.87890625)] {
            self.art.draw(
                i,
                (tick / 10) as usize,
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
            if slider.icon {
                self.icons.draw(slider.id, 0, place * scale(0.4), camera, false);
            } else {
                self.art.draw(slider.id, slider.look, place, camera, false);
            }
        }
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
            let point = Vec3::new(
                x - 200. * left - 301. * (ASPECT - 4. / 3.) * (fov / 2.).tan(),
                *y,
                -301.,
            );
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
    }
    pub fn show(
        &mut self,
        world: &World,
        pad: &mut Pad,
        ui: &mut Ui,
        audio: &mut Audio<'_>,
        watched: bool,
    ) -> Result<Next> {
        let fade = self.layout.fade;
        let mut leaving = None;
        audio.sound(self.layout.sounds.open);
        for tick in 1..=self.layout.patience + fade {
            pad.read();
            if pad.pressed & QUIT != 0 {
                return Ok(Next::Quit);
            }
            if watched && pad.pressed & START != 0 {
                return Ok(Next::Title);
            }
            if leaving.is_none()
                && (tick >= self.layout.patience
                    || !watched
                        && pad.pressed & (CROSS | CIRCLE | SQUARE | TRIANGLE | START | L | R | SELECT) != 0)
            {
                leaving = Some(tick);
                audio.fade();
            }
            if tick == 20 && leaving.is_none() {
                audio.sound(self.layout.sounds.burst);
            }
            ui.begin();
            self.draw(world, tick);
            let dark = fade
                .saturating_sub(tick)
                .max(leaving.map_or(0, |start| tick - start));
            ui.overlay([0, 0, 0, (dark * 255 / fade) as u8]);
            #[cfg(all(feature = "preview", not(target_os = "vita")))]
            if matches!(tick, 12 | 35 | 90 | 175)
                && matches!(
                    std::env::var("CAPSULE_CAPTURE").as_deref(),
                    Ok("versus" | "force_battle" | "demo" | "demo_skip")
                )
            {
                screenshot(ui, &format!("versus-{tick}.ppm"))?;
            }
            ui.finish();
            if dark >= fade {
                pad.reserved |= pad.raw;
                return Ok(Next::Battle(tick));
            }
        }
        Ok(Next::Battle(self.layout.patience + fade))
    }
}
