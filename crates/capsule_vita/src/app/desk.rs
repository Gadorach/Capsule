//! The opening and main menu share the desk in stff. The disc contains
//! the lettering and screws as separate models, already placed on the desk.
use super::*;
use crate::{
    audio::Audio,
    render::screen::{self, ASPECT, Figure, Pieces},
};
use capsule_model::scene::SceneCamera;
use glam::{Affine3A, Mat4, Vec2, Vec3};
use serde::Deserialize;
use std::collections::BTreeMap;
mod globe;

pub(super) const ONLINE: usize = 7;

#[derive(Deserialize)]
struct Screen<T> {
    values: T,
}
#[derive(Deserialize)]
struct Title {
    patience: u32,
    fade: u32,
    room: Vec<[usize; 2]>,
    gear_turn: f32,
    cursor_turn: f32,
    cursor: usize,
    cursor_frame: usize,
    choices: Vec<Gear>,
    field_of_view: f32,
}
#[derive(Deserialize)]
struct Gear {
    gear: usize,
    ring: usize,
    label: usize,
    next: [usize; 4],
}
#[derive(Deserialize)]
struct Opening {
    scenes: BTreeMap<String, Source>,
    values: Sequence,
}
#[derive(Deserialize)]
struct Source {
    file: String,
}
#[derive(Deserialize)]
struct Sequence {
    steps: Vec<Step>,
    room: Vec<[usize; 2]>,
    shadows: Vec<[usize; 2]>,
    shadow: crate::visuals::Floor,
    borgs: BTreeMap<String, String>,
    plays: BTreeMap<String, BTreeMap<String, String>>,
}
#[derive(Deserialize)]
struct Step {
    stage: Option<u32>,
    wait: Option<u32>,
    shot: Option<Shot>,
    sound: Option<i64>,
    music: Option<u32>,
    shows: Option<String>,
    #[serde(default)]
    plays: BTreeMap<String, String>,
}
#[derive(Deserialize)]
struct Shot {
    scene: String,
    first: Option<f32>,
    last: Option<f32>,
}

struct Actor {
    figure: Figure,
    visible: bool,
    left: u32,
    ribbon: Vec<[Vec3; 2]>,
    spark: Option<(usize, Vec3)>,
    last_mark: i64,
    orb: Option<Affine3A>,
}

struct Intro {
    values: Sequence,
    room: Pieces,
    reveal: screen::Reveal,
    cameras: BTreeMap<String, SceneCamera>,
    effects: crate::render::Effects,
    figures: BTreeMap<String, Actor>,
}

struct IntroData {
    values: Sequence,
    room: Pieces,
    reveal: screen::Reveal,
    cameras: BTreeMap<String, SceneCamera>,
    effects: BTreeMap<capsule_content::asset::AssetReference, capsule_model::scene::SceneFile>,
    figures: BTreeMap<String, screen::FigureData>,
}

// The original title has static letters and two nested moving parts per O.
// The two outer rings run in opposite directions at the desktop logo's
// 0.75 degrees per tick. Keep the centre and gold face fixed as they fall.
const GEAR_PERIOD: u32 = 480;
fn prop(id: usize, age: u32) -> Option<(f32, f32)> {
    let delay = match id {
        51 => 0,
        52 => 24,
        53 => 16,
        54 => 8,
        48 | 49 => 20,
        47 | 50 => 30,
        _ => return Some((0., 0.)),
    };
    let elapsed = age.checked_sub(delay)?;
    let n = elapsed.min(60) as f32;
    if id >= 51 {
        let step = age.saturating_sub(60).min(30) as f32;
        let height = (1000. - 8. * n - 0.75 * n * (n - 1.)).max(60.) - step * 2.;
        let angle = if step == 30. {
            0.
        } else {
            -12. * step * (step + 1.)
        };
        return Some((height, angle));
    }
    let height = match elapsed {
        0..=11 => (1000. - 40. * n - 4. * n * (n - 1.)).max(0.),
        12..=17 => [-40., 40., -20., 20., -10., 10.][elapsed as usize - 12],
        _ => 0.,
    };
    let turn = match id {
        48 => -0.75,
        50 => 0.75,
        _ => 0.,
    };
    Some((height, turn * (age % GEAR_PERIOD) as f32))
}

fn warp_place(origin: Vec3, left: u32) -> Affine3A {
    let width = 0.1 + 0.9 * (std::f32::consts::FRAC_PI_2 * left as f32 / 10.).sin();
    let scale = Affine3A::from_scale(Vec3::new(width, 5. - 4. * width, width));
    Affine3A::from_translation(origin) * scale * Affine3A::from_translation(-origin)
}

fn layout() -> Result<Title> {
    Ok(
        toml::from_str::<Screen<Title>>(include_str!("../../../../content/definitions/screens/title.toml"))?
            .values,
    )
}

const LETTERS: [usize; 9] = [28, 29, 30, 31, 32, 33, 12, 13, 14];

fn separate_inlays(title: &mut capsule_model::scene::SceneFile) {
    // The lettering is modelled as gold faces on top of coloured blocks.
    // Even the order varies: the upper O has its gold mesh first. Keep
    // every face clear of its backing, including during the gears' bounce.
    for mesh in &mut title.model.meshes {
        if (LETTERS.contains(&mesh.part) || matches!(mesh.part, 47 | 49))
            && !title.model.materials[mesh.material].is_lit
        {
            for v in &mut mesh.vertices {
                v.position.y += 1.;
            }
        }
    }
}

pub(super) struct Desk {
    title: Pieces,
    globe: globe::Globe,
    back_to_globe: Option<(usize, usize)>,
    layout: Title,
    tick: u32,
    targets: Vec<Vec<[Vec3; 3]>>,
    pointer: Pointer,
    sky_path: Vec<Affine3A>,
    gear_age: u32,
    intro: Option<Intro>,
}

impl Desk {
    pub fn prepare(lib: &capsule_content::library::ContentLibrary) -> Result<Self> {
        let layout = layout()?;
        ensure!(layout.choices.len() == ONLINE, "Unexpected retail choices");
        let mut title = screen::scene(lib, "stff.pzz")?;
        ensure!(title.pieces.len() >= 83, "Incomplete title scene");
        separate_inlays(&mut title);
        let mut targets = vec![Vec::new(); title.pieces.len()];
        for gear in &layout.choices {
            for id in [gear.gear, gear.ring, gear.label] {
                let inverse = title.pieces[id].place().inverse();
                for mesh in title.model.meshes.iter().filter(|m| m.part == id) {
                    for t in mesh.indices.chunks_exact(3) {
                        targets[id].push(
                            [t[0], t[1], t[2]]
                                .map(|n| inverse.transform_point3(mesh.vertices[n as usize].position)),
                        );
                    }
                }
            }
        }
        let sky = &title.pieces[55];
        let sky_path = (0..=59)
            .map(|n| {
                let pose = sky.pose(&capsule_model::scene::PieceMoment {
                    animation: sky.animations.first().map(|a| (a, n as f32)),
                    ..Default::default()
                });
                pose.joints.first().copied().unwrap_or_default()
            })
            .collect();
        let title = Pieces::prepare(title, |id| {
            if id == layout.cursor {
                layout.cursor_frame + 1
            } else {
                1
            }
        });
        Ok(Self {
            title,
            globe: globe::Globe::prepare()?,
            back_to_globe: None,
            layout,
            tick: 0,
            targets,
            pointer: Pointer::default(),
            sky_path,
            gear_age: 0,
            intro: None,
        })
    }

    pub fn upload(&mut self) {
        self.title.upload();
        self.globe.upload();
    }
    pub fn patience(&self) -> u32 {
        self.layout.patience
    }
    pub fn touching(&self) -> bool {
        self.pointer.held
    }
    pub fn leave_for_demo(
        &mut self,
        ui: &mut Ui,
        pad: &mut Pad,
        audio: &mut Audio<'_>,
    ) -> Result<demo::Mode> {
        let fade = self.layout.fade;
        audio.fade_ticks(fade);
        for tick in 1..=fade {
            pad.read();
            if pad.pressed & QUIT != 0 {
                return Ok(demo::Mode::Quit);
            }
            if pad.pressed & START != 0 {
                return Ok(demo::Mode::Title);
            }
            ui.begin();
            self.show(449., None)?;
            ui.overlay([0, 0, 0, (255 * tick / fade) as u8]);
            ui.finish();
        }
        Ok(demo::Mode::Requested)
    }
    fn centre(&self, item: usize) -> Vec3 {
        if item == ONLINE {
            self.globe.centre
        } else {
            self.title
                .place(self.layout.choices[item].gear)
                .translation
                .into()
        }
    }

    // title.rhai keeps the original links unless the projected globe is
    // closer in the requested direction. An immediate reversal retraces
    // the last step off the globe, even from a gear with a nearer neighbour.
    pub fn direction(&mut self, current: usize, buttons: u32) -> Result<usize> {
        let Some(dir) = [UP, DOWN, LEFT, RIGHT].iter().position(|b| buttons & b != 0) else {
            return Ok(current);
        };
        let way = [-Vec2::Y, Vec2::Y, -Vec2::X, Vec2::X][dir];
        let mut moment = self.title.view(449.)?;
        moment.field_of_view = self.layout.field_of_view;
        let camera = screen::camera(moment);
        let from = pixel(camera, self.centre(current));
        let distance = |i| {
            let delta = pixel(camera, self.centre(i)) - from;
            let ahead = delta.dot(way);
            let aside = delta.perp_dot(way).abs();
            (ahead > 1. && ahead >= aside * 0.5).then_some(ahead + 2. * aside)
        };
        if current == ONLINE {
            let next = (0..ONLINE)
                .filter_map(|i| Some((i, distance(i)?)))
                .min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((i, _)) = next {
                self.back_to_globe = Some((i, dir ^ 1));
                return Ok(i);
            }
            return Ok(current);
        }
        let gear = self.layout.choices[current].next[dir];
        let next = if self.back_to_globe == Some((current, dir))
            || distance(ONLINE).is_some_and(|d| distance(gear).is_none_or(|old| d < old))
        {
            ONLINE
        } else {
            gear
        };
        if next != current {
            self.back_to_globe = None;
        }
        Ok(next)
    }

    fn caption(&self, g: &Gear, eye: Vec3) -> Affine3A {
        let place = self.title.place(g.label);
        // The caption is printed on the XZ plane, facing the eye.
        let ahead = (glam::Vec3A::from(eye) - place.translation).normalize_or(glam::Vec3A::Y);
        let bottom = glam::Vec3A::X.cross(ahead).normalize_or(glam::Vec3A::Z);
        Affine3A {
            translation: place.translation,
            matrix3: glam::Mat3A::from_cols(ahead.cross(bottom), ahead, bottom),
        }
    }

    pub fn touch(&mut self, selected: &mut usize, digital: bool) -> Result<bool> {
        let mut xy = [0.; 2];
        if digital {
            self.pointer = Pointer::default();
            return Ok(false);
        }
        let point = (unsafe { menu_pointer(xy.as_mut_ptr()) } != 0).then(|| Vec2::from(xy));
        self.point(selected, point)
    }
    fn point(&mut self, selected: &mut usize, point: Option<Vec2>) -> Result<bool> {
        let Some(point) = point else {
            let confirm = self.pointer.held && self.pointer.item.is_some();
            self.pointer = Pointer::default();
            return Ok(confirm);
        };
        self.back_to_globe = None;
        let mut moment = self.title.view(449.)?;
        moment.field_of_view = self.layout.field_of_view;
        let camera = screen::camera(moment);
        let mut best = None;
        let mut nearest = f32::INFINITY;
        let angle = (self.layout.gear_turn * self.tick as f32).to_radians();
        // Use the previous frame's projected triangles, including the
        // moving text. Allow a wider release zone once a touch snaps.
        for (i, g) in self.layout.choices.iter().enumerate() {
            let held = self.pointer.item == Some(i);
            for id in [g.gear, if i == *selected { g.label } else { g.ring }] {
                let place = if id == g.label {
                    self.caption(g, moment.eye)
                } else {
                    self.title.place(id)
                        * Affine3A::from_rotation_y(if id == g.gear { angle } else { -angle })
                };
                let projection = camera * Mat4::from(place);
                for triangle in &self.targets[id] {
                    let projected = triangle.map(|v| pixel(projection, v));
                    let d = distance_squared(point, projected);
                    if d <= if held { 18. * 18. } else { 8. * 8. } && (d < nearest || held) {
                        best = Some(i);
                        nearest = if held { -1. } else { d };
                        if held || d == 0. {
                            break;
                        }
                    }
                }
            }
        }
        let held = self.pointer.item == Some(ONLINE);
        let d = self
            .globe
            .distance(point, self.tick, camera, moment.eye, *selected == ONLINE);
        if d <= if held { 18. * 18. } else { 8. * 8. } && (d < nearest || held) {
            best = Some(ONLINE);
        }
        if let Some(i) = best {
            *selected = i;
        }
        let anchor = pixel(camera, self.centre(*selected));
        self.pointer.move_to(point, best, anchor);
        Ok(false)
    }

    fn room(&self, camera: Mat4, age: Option<u32>, opening: Option<&Pieces>) {
        // The carpet's lower edge goes through the floor by 0.05 units.
        // Lay it on the bare floor before any furniture or shadows, with
        // the floor itself providing depth for the rest of the room.
        self.title.show(0, camera);
        if let Some(room) = opening {
            room.draw(9, 0, room.place(9), camera, false);
        }
        for &[first, last] in &self.layout.room {
            for id in first..=last {
                if !matches!(id, 0 | 69..=82) {
                    self.title.show(id, camera);
                }
            }
        }
        // These multiply the finished desk. They must never compete with
        // the base or the rotating parts of the logo for depth.
        for id in 69..=82 {
            self.title.decal(id, camera);
        }
        self.title.show(34, camera);
        for id in LETTERS {
            self.title.show(id, camera);
        }
        let Some(age) = age else { return };
        for id in [48, 49, 50, 47, 51, 52, 53, 54] {
            let Some((y, turn)) = prop(id, age) else { continue };
            let place = Affine3A::from_translation(Vec3::Y * y)
                * self.title.place(id)
                * Affine3A::from_rotation_y(turn.to_radians());
            self.title.draw(id, 0, place, camera, true);
        }
    }

    pub fn options_camera(&self) -> Result<Mat4> {
        self.camera_at(589.)
    }
    pub fn camera_at(&self, frame: f32) -> Result<Mat4> {
        let mut moment = self.title.view(frame)?;
        moment.field_of_view = self.layout.field_of_view;
        Ok(screen::camera(moment))
    }

    pub fn show(&mut self, frame: f32, selected: Option<usize>) -> Result<()> {
        self.tick = self.tick.wrapping_add(1);
        let mut moment = self.title.view(frame)?;
        moment.field_of_view = self.layout.field_of_view;
        let camera = screen::camera(moment);
        self.gear_age = self.gear_age.wrapping_add(1);
        self.room(camera, Some(GEAR_PERIOD + self.gear_age % GEAR_PERIOD), None);
        let angle = (self.layout.gear_turn * self.tick as f32).to_radians();
        for (n, g) in self.layout.choices.iter().enumerate() {
            if frame > 500. && n != 5 {
                continue;
            }
            let gear = self.title.place(g.gear) * Affine3A::from_rotation_y(angle);
            self.title.draw(g.gear, 0, gear, camera, true);
            if selected != Some(n) || self.pointer.held && self.pointer.item.is_none() {
                let ring = self.title.place(g.ring) * Affine3A::from_rotation_y(-angle);
                self.title.draw(g.ring, 0, ring, camera, true);
            }
        }
        let labelled = !self.pointer.held || self.pointer.item.is_some();
        if frame <= 500. {
            self.globe.draw(0, self.tick, camera, moment.eye);
            if selected != Some(ONLINE) || !labelled {
                self.globe.draw(1, self.tick, camera, moment.eye);
            }
        }
        if let Some(i) = selected {
            let centre = if self.pointer.held {
                self.pointer.position
            } else {
                pixel(camera, self.centre(i))
            };
            let point = (centre - Vec2::new(480., 272.)) * Vec2::new(1. / 480., -1. / 272.);
            let projection =
                glam::camera::rh::proj::opengl::perspective(30f32.to_radians(), ASPECT, 1., 2000.);
            let cursor = Affine3A::from_translation(Vec3::new(
                point.x * ASPECT * 267.9492,
                point.y * 267.9492,
                -1000.,
            )) * Affine3A::from_rotation_z(
                (self.tick as f32 * self.layout.cursor_turn).to_radians(),
            ) * Affine3A::from_scale(Vec3::splat(if self.pointer.held {
                self.pointer.size
            } else {
                1.
            }));
            self.title.draw(
                self.layout.cursor,
                self.layout.cursor_frame,
                cursor,
                projection,
                false,
            );
            if labelled && i == ONLINE {
                self.globe.draw(2, self.tick, camera, moment.eye);
            } else if labelled {
                let g = &self.layout.choices[i];
                self.title
                    .draw(g.label, 0, self.caption(g, moment.eye), camera, false);
            }
        }
        Ok(())
    }

    pub fn opening(
        &mut self,
        game: &Game,
        ui: &mut Ui,
        pad: &mut Pad,
        audio: &mut Audio<'_>,
    ) -> Result<bool> {
        self.play_opening(game, ui, pad, audio, true)
    }
    pub fn opening_without_logos(
        &mut self,
        game: &Game,
        ui: &mut Ui,
        pad: &mut Pad,
        audio: &mut Audio<'_>,
    ) -> Result<bool> {
        self.play_opening(game, ui, pad, audio, false)
    }
    fn play_opening(
        &mut self,
        game: &Game,
        ui: &mut Ui,
        pad: &mut Pad,
        audio: &mut Audio<'_>,
        logos: bool,
    ) -> Result<bool> {
        checkpoint!("Opening: room cached={}", self.intro.is_some());
        let lib = &game.library;
        let result = (|| -> Result<Option<bool>> {
            audio.fade();
            let camera = self.title.camera.clone().context("Missing title camera")?;
            let mut skip = false;
            let mut quit = false;
            let data = std::thread::scope(|scope| -> Result<Option<IntroData>> {
                let loader = if self.intro.is_none() {
                    Some(
                        std::thread::Builder::new()
                            .stack_size(4 * 1024 * 1024)
                            .spawn_scoped(scope, move || Self::prepare_intro(game, camera))?,
                    )
                } else {
                    None
                };
                let mut tick = 0;
                while logos && (tick < 180 || loader.as_ref().is_some_and(|w| !w.is_finished())) {
                    pad.read();
                    quit |= pad.pressed & QUIT != 0;
                    skip |= pad.pressed & (START | CROSS | CIRCLE) != 0;
                    if quit || skip {
                        break;
                    }
                    ui.begin();
                    self.maker(0, 0)?;
                    if tick < 60 {
                        ui.overlay([0, 0, 0, logo_fade(tick)]);
                    }
                    capture(ui, "intro-0", tick == 90)?;
                    ui.finish();
                    tick += 1;
                }
                loader
                    .map(|w| w.join().map_err(|_| anyhow::anyhow!("Opening loader failed"))?)
                    .transpose()
            })?;
            if quit {
                return Ok(Some(false));
            }
            if let Some(data) = data {
                checkpoint!("Opening: uploading actors and effects");
                self.intro = Some(Self::upload_intro(game, data)?);
            }
            if skip {
                return Ok(None);
            }
            let mut intro = self.intro.take().context("Missing opening")?;
            checkpoint!("Opening: camera sequence");
            let result = self.fight(game, ui, pad, audio, &mut intro);
            self.intro = Some(intro);
            result
        })();
        match result {
            Ok(Some(false)) => return Ok(false),
            Ok(Some(true)) => return Ok(true),
            Ok(None) => {}
            Err(error) => checkpoint!("Opening skipped: {error:#}"),
        }
        audio.music(lib, 29, 1.);
        Ok(true)
    }

    fn maker(&self, frame: usize, t: u32) -> Result<()> {
        let camera = screen::camera(self.title.view(frame as f32)?);
        let sky = self.sky_path[frame] * Affine3A::from_scale(Vec3::new(1.03, 1., 1.));
        if t < 10 {
            self.title.draw(65, 0, self.title.place(65), camera, false);
        }
        self.title.draw(55, 0, sky, camera, true);
        Ok(())
    }

    fn prepare_intro(game: &Game, title_camera: SceneCamera) -> Result<IntroData> {
        let lib = &game.library;
        let opening: Opening = toml::from_str(include_str!(
            "../../../../content/definitions/screens/opening.toml"
        ))?;
        let values = opening.values;
        let file = screen::scene(lib, "tl00_mdl.arc")?;
        let reveal = screen::Reveal::new(&file);
        let room = Pieces::prepare(file, |i| usize::from(i >= 5));
        let mut cameras = BTreeMap::<String, SceneCamera>::new();
        for shot in values.steps.iter().filter_map(|s| s.shot.as_ref()) {
            if !cameras.contains_key(&shot.scene) {
                let c = if shot.scene == "title" {
                    Some(title_camera.clone())
                } else {
                    screen::scene(lib, &opening.scenes[&shot.scene].file)?.camera
                };
                cameras.insert(shot.scene.clone(), c.context("Missing opening camera")?);
            }
        }
        let effects = crate::render::Effects::prepare_opening(lib, &game.rules)?;
        let mut figures = BTreeMap::new();
        for (kind, name) in &values.borgs {
            figures.insert(kind.clone(), screen::FigureData::load(game, name, true)?);
        }
        Ok(IntroData {
            values,
            room,
            reveal,
            cameras,
            effects,
            figures,
        })
    }

    fn upload_intro(game: &Game, data: IntroData) -> Result<Intro> {
        let IntroData {
            values,
            mut room,
            reveal,
            cameras,
            effects,
            figures: actors,
        } = data;
        room.upload();
        let effects = crate::render::Effects::shared(&game.library, &game.rules, effects)?;
        let mut figures = BTreeMap::new();
        for (kind, figure) in actors {
            figures.insert(
                kind,
                Actor {
                    figure: figure.upload().finish(),
                    visible: false,
                    left: 0,
                    ribbon: Vec::new(),
                    spark: None,
                    last_mark: 0,
                    orb: None,
                },
            );
        }
        Ok(Intro {
            values,
            room,
            reveal,
            cameras,
            effects,
            figures,
        })
    }
    // A skipped opening starts the title music; a complete one hands it on.
    fn fight(
        &mut self,
        game: &Game,
        ui: &mut Ui,
        pad: &mut Pad,
        audio: &mut Audio<'_>,
        intro: &mut Intro,
    ) -> Result<Option<bool>> {
        let lib = &game.library;
        let Intro {
            values,
            room,
            reveal,
            cameras,
            effects,
            figures,
        } = intro;
        let mut frame_fx = Frame::default();
        for actor in figures.values_mut() {
            actor.figure.borg.play("idle")?;
            actor.visible = false;
            actor.left = 0;
            actor.last_mark = 0;
            actor.ribbon.clear();
            actor.spark = None;
            actor.orb = None;
        }
        self.tick = 0;
        self.gear_age = 0;
        let mut arrivals = 0;
        let language = if lib.assets.disc().image.game_id() == "GG4J08" {
            "ja"
        } else {
            "en"
        };
        let mut track = &cameras["title"];
        let mut frame = 0.;
        let mut last = 0.;
        let mut stage = 0;
        let mut age = 0;
        for (index, step) in values.steps.iter().enumerate().skip(1) {
            if let Some(number) = step.music {
                audio.music(lib, number, if number == 27 { 0.5 } else { 1. });
            }
            if let Some(sound) = step.sound {
                audio.sound(sound);
            }
            if let Some(next) = step.stage {
                stage = next;
            }
            if let Some(shot) = &step.shot {
                track = &cameras[&shot.scene];
                frame = shot.first.unwrap_or(0.);
                last = shot
                    .last
                    .unwrap_or_else(|| track.animations.first().map_or(0., |a| a.length));
            }
            for (kind, clip) in &step.plays {
                let movement = values
                    .plays
                    .get(clip)
                    .and_then(|p| p.get(language))
                    .unwrap_or(clip);
                if let Some(actor) = figures.get_mut(kind) {
                    actor.figure.borg.play(movement)?;
                    actor.last_mark = 0;
                    actor.ribbon.clear();
                }
            }
            if let Some(name) = &step.shows
                && let Some(f) = figures.get_mut(name)
            {
                f.visible = true;
            }
            let duration = step.wait.unwrap_or_else(|| (last - frame).ceil().max(1.) as u32);
            for t in 0..duration {
                pad.read();
                if pad.pressed & QUIT != 0 {
                    return Ok(Some(false));
                }
                if pad.pressed & (START | CROSS | CIRCLE) != 0 {
                    return Ok(None);
                }
                ui.begin();
                let moment = track.moment(0, frame);
                let camera = if stage == 3 {
                    screen::action_camera(moment)
                } else {
                    screen::camera(moment)
                };
                self.room(camera, (stage >= 9).then_some(age), Some(room));
                for &[first, last] in &values.room {
                    for id in first..=last {
                        if !matches!(id, 9 | 27 | 28 | 31) {
                            room.show(id, camera);
                        }
                    }
                }
                for &[first, last] in &values.shadows {
                    for id in first..=last {
                        room.decal(id, camera);
                    }
                }
                for id in [27, 28, 31] {
                    room.decal(id, camera);
                }
                if index == 1 {
                    self.maker(frame as usize, t)?;
                }
                let fx = &mut frame_fx.visuals;
                fx.pieces.clear();
                fx.places.clear();
                fx.trails.clear();
                for (
                    kind,
                    Actor {
                        figure,
                        visible,
                        left,
                        ribbon,
                        spark,
                        last_mark,
                        orb,
                    },
                ) in figures.iter_mut()
                {
                    if stage == 3 && arrivals < 40 {
                        if !*visible {
                            let pose = figure.borg.pose();
                            *orb = Some(pose.placement.inverse() * pose.joint(Some(1)));
                        }
                        if orb.is_some() {
                            reveal.draw(if kind == "robot" { 3 } else { 4 }, arrivals, *orb, moment);
                        }
                    }
                    if *visible {
                        let unit = figure.borg.unit();
                        let mark = unit.state().body.sequence.mark;
                        if mark == 1 && *last_mark != 1 {
                            *left = 10;
                            audio.sound(242);
                        }
                        if mark == 3 && *last_mark != 3 {
                            let origin = unit.pose().placement.inverse() * unit.pose().joint(Some(0));
                            *spark = Some((0, origin.translation.into()));
                        }
                        *last_mark = mark;
                        if *left == 0 {
                            fx.opening_shadows(unit, &game.rules.definition().shadows, &values.shadow);
                            fx.opening_figure(unit, Affine3A::IDENTITY, self.tick as usize, ribbon, *spark);
                        }
                        if let Some((age, _)) = spark {
                            *age += 1;
                        }
                        if *left > 0 {
                            *left -= 1;
                            if *left == 0 {
                                *visible = false;
                            } else {
                                let pose = unit.pose();
                                let origin = pose.placement.inverse() * pose.joint(Some(0));
                                figure.warp(camera, warp_place(origin.translation.into(), *left));
                            }
                        } else {
                            figure.draw(camera, Affine3A::IDENTITY);
                        }
                    }
                    if stage <= 3 {
                        figure.borg.advance(Affine3A::IDENTITY)?;
                    }
                }
                if stage == 3 {
                    arrivals += 1;
                }
                if !fx.pieces.is_empty() || !fx.trails.is_empty() {
                    fx.decorative_from = fx.pieces.len();
                    effects.load_visible(lib, &frame_fx)?;
                    effects.draw(&frame_fx.visuals, camera);
                }
                if stage >= 9 {
                    match age {
                        32 | 42 => audio.sound(379),
                        60 => audio.sound(378),
                        120 => audio.sound(377),
                        _ => {}
                    }
                    if (120..240).contains(&age) {
                        let elapsed = age - 120;
                        let shade = (elapsed + 1).min(120 - elapsed).min(15);
                        ui.overlay([0, 0, 0, (shade * 8) as u8]);
                        for id in 0..3 {
                            reveal.draw(id, elapsed, None, moment);
                        }
                    }
                    if stage == 12 {
                        room.show(16, camera);
                        let placement = Affine3A::from_translation(Vec3::new(0.824, -154.857, -862.24))
                            * Affine3A::from_rotation_x(90f32.to_radians());
                        room.draw(
                            15,
                            0,
                            placement,
                            glam::camera::rh::proj::opengl::perspective(
                                41f32.to_radians(),
                                ASPECT,
                                1.,
                                2000.,
                            ),
                            false,
                        );
                    }
                    age += 1;
                    self.gear_age = age;
                }
                #[cfg(all(feature = "preview", not(target_os = "vita")))]
                if t == duration / 2 {
                    capture(ui, &format!("intro-{index}"), true)?;
                }
                #[cfg(all(feature = "preview", not(target_os = "vita")))]
                if std::env::var_os("CAPSULE_COMPARE").is_some()
                    && (index == 16
                        || index == 6
                        || matches!(index, 8 | 12) && t % 3 == 0
                        || index == 18 && t >= 40
                        || index == 19 && t % 6 == 0
                        || index == 17 && t % 5 == 0
                        || index == 3 && t % 4 == 0)
                {
                    screenshot(ui, &format!("step-{index}-{t}.ppm"))?;
                }
                ui.finish();
                frame = (frame + 1.).min(last);
                self.tick += 1;
            }
        }
        Ok(Some(true))
    }
}

unsafe extern "C" {
    pub(super) fn menu_pointer(xy: *mut f32) -> i32;
}

fn pixel(projection: Mat4, point: Vec3) -> Vec2 {
    (projection.project_point3(point).truncate() * Vec2::new(1., -1.) + Vec2::ONE) * Vec2::new(480., 272.)
}

fn distance_squared(point: Vec2, [a, b, c]: [Vec2; 3]) -> f32 {
    let mut distance = f32::INFINITY;
    let mut sign = 0;
    for (v, w) in [(a, b), (b, c), (c, a)] {
        let edge = w - v;
        let relative = point - v;
        let along = (edge.dot(relative) / edge.length_squared().max(1e-8)).clamp(0., 1.);
        distance = distance.min((relative - along * edge).length_squared());
        sign += if edge.perp_dot(relative) > 0. { 1 } else { -1 };
    }
    if (sign == 3 || sign == -3) && (b - a).perp_dot(c - a).abs() > 1e-5 {
        0.
    } else {
        distance
    }
}

#[derive(Default)]
struct Pointer {
    held: bool,
    item: Option<usize>,
    position: Vec2,
    size: f32,
    from: Vec2,
    initial: f32,
    phase: f32,
}
impl Pointer {
    fn move_to(&mut self, point: Vec2, item: Option<usize>, anchor: Vec2) {
        if !self.held {
            self.held = true;
            self.position = point;
            self.size = 0.6;
            self.phase = 1.;
        }
        if self.item != item {
            self.item = item;
            self.from = self.position;
            self.initial = self.size;
            self.phase = 0.;
        }
        self.phase = (self.phase + 1. / (0.14 * 60.)).min(1.);
        let t = self.phase * self.phase * (3. - 2. * self.phase);
        let (end, size) = if item.is_some() {
            (anchor, 1.)
        } else {
            (point, 0.6)
        };
        self.position = self.from.lerp(end, t);
        self.size = self.initial + (size - self.initial) * t;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_teeth_turn_while_the_inlays_stay_still() {
        for tick in 120..=180 {
            assert_eq!(prop(47, tick), Some((0., 0.)));
            assert_eq!(prop(49, tick), Some((0., 0.)));
            assert_eq!(prop(48, tick).unwrap().1, -prop(50, tick).unwrap().1);
        }
        assert_ne!(prop(48, 120), prop(48, 121));
        assert_eq!(prop(48, 121).unwrap().1 - prop(48, 120).unwrap().1, -0.75);
        assert_eq!(prop(50, 121), prop(50, 121 + GEAR_PERIOD));
        assert_eq!(prop(51, 90), Some((0., 0.)));
        assert_eq!(prop(28, 0), Some((0., 0.)));
    }
    #[test]
    fn shadows_follow_the_landing_then_move_up_to_the_desk() -> Result<()> {
        let opening: Opening = toml::from_str(include_str!(
            "../../../../content/definitions/screens/opening.toml"
        ))?;
        let floor = opening.values.shadow;
        for foot in [
            Vec3::new(-29.84, -1511.45, 4299.81),
            Vec3::new(524.86, -1517.69, 4236.95),
        ] {
            assert_eq!(floor.under(foot), Some(-1528.));
        }
        let desk = Vec3::new(-58.71, 17.93, 1204.38);
        assert_eq!(floor.under(desk), Some(0.));
        assert_eq!(floor.under(desk.with_y(-1512.)), Some(-1528.));
        assert_eq!(floor.under(desk.with_z(4800.)), None);
        Ok(())
    }
    #[test]
    fn the_warp_stretches_around_the_actor_not_the_room_origin() {
        let pivot = Vec3::new(130., 0., 1240.);
        for left in 1..10 {
            let transform = warp_place(pivot, left);
            assert!(transform.transform_point3(pivot).abs_diff_eq(pivot, 0.001));
            assert!(transform.matrix3.x_axis.x < 1. && transform.matrix3.y_axis.y > 1.);
        }
    }
    #[test]
    fn snap_follows_the_projected_surface_and_reverses_smoothly() {
        let triangle = [Vec2::ZERO, Vec2::X * 20., Vec2::Y * 20.];
        assert_eq!(distance_squared(Vec2::splat(1.), triangle), 0.);
        assert_eq!(distance_squared(Vec2::new(6., -3.), triangle), 9.);
        assert!(distance_squared(Vec2::splat(19.), triangle) > 100.);
        let mut cursor = Pointer::default();
        for _ in 0..4 {
            cursor.move_to(Vec2::ZERO, Some(1), Vec2::splat(50.));
        }
        let x = cursor.position.x;
        assert!(x > 0. && x < 50.);
        cursor.move_to(Vec2::ZERO, None, Vec2::ZERO);
        assert!(cursor.position.x > 0. && cursor.position.x < x);
        for _ in 0..10 {
            cursor.move_to(Vec2::ZERO, Some(2), Vec2::splat(150.));
        }
        assert_eq!(cursor.position, Vec2::splat(150.));
        assert_eq!(cursor.size, 1.);
    }
    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn globe_uses_desktop_directions_and_touch_release() -> Result<()> {
        let disc = std::env::var_os("CAPSULE_DISC").context("disc")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("cache")?;
        let game = Game::load(crate::paths(disc.into(), "../../content"), Path::new(&cache))?;
        let mut desk = Desk::prepare(&game.library)?;
        let mut selected = 0;
        for (button, expected) in [(LEFT, 2), (LEFT, ONLINE), (UP, 6), (DOWN, ONLINE)] {
            selected = desk.direction(selected, button)?;
            assert_eq!(selected, expected);
        }
        let mut moment = desk.title.view(449.)?;
        moment.field_of_view = desk.layout.field_of_view;
        let centre = pixel(screen::camera(moment), desk.globe.centre);
        for tick in [0, 45, 100, 300] {
            desk.tick = tick;
            selected = 0;
            assert!(!desk.point(&mut selected, Some(centre))?);
            assert_eq!(selected, ONLINE);
            assert!(!desk.point(&mut selected, Some(centre))?);
            assert!(desk.point(&mut selected, None)?);
            assert!(!desk.point(&mut selected, None)?);
            desk.point(&mut selected, Some(centre))?;
            desk.point(&mut selected, Some(Vec2::ZERO))?;
            assert!(!desk.point(&mut selected, None)?);
        }
        let mut reached = [false; ONLINE + 1];
        reached[0] = true;
        for _ in 0..=ONLINE {
            for i in 0..=ONLINE {
                if reached[i] {
                    for button in [UP, DOWN, LEFT, RIGHT] {
                        desk.back_to_globe = None;
                        reached[desk.direction(i, button)?] = true;
                    }
                }
            }
        }
        assert!(reached.into_iter().all(|yes| yes));
        Ok(())
    }
    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn room_decals_use_multiplication_and_the_opening_has_foot_shadows() -> Result<()> {
        let disc = std::env::var_os("CAPSULE_DISC").context("disc")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("cache")?;
        let game = Game::load(
            crate::paths(disc.into(), "../../content"),
            std::path::Path::new(&cache),
        )?;
        let landing = screen::scene(&game.library, "tdc06.arc")?
            .camera
            .context("Landing shot")?;
        for tick in 25..=30 {
            let moment = landing.moment(0, tick as f32);
            let visor = moment.eye + (moment.focus - moment.eye).normalize() * 84.;
            let depth = screen::action_camera(moment).project_point3(visor).z;
            assert!((-1.0..1.0).contains(&depth), "Clipped visor at {tick}");
        }
        for (file, range) in [("stff.pzz", 69..=82), ("tl00_mdl.arc", 27..=36)] {
            let mut scene = screen::scene(&game.library, file)?;
            if file == "tl00_mdl.arc" {
                let carpet = scene
                    .model
                    .meshes
                    .iter()
                    .find(|m| m.part == 9)
                    .context("Carpet")?;
                let top = carpet
                    .vertices
                    .iter()
                    .map(|v| v.position.y)
                    .fold(f32::NEG_INFINITY, f32::max);
                assert!((top - crate::visuals::Floor::CARPET_TOP).abs() < 0.1);
            } else {
                separate_inlays(&mut scene);
                let materials = &scene.model.materials;
                for id in LETTERS.into_iter().chain([47, 49]) {
                    // The Japanese lettering uses fewer pieces.
                    if LETTERS.contains(&id) && !scene.model.meshes.iter().any(|m| m.part == id) {
                        continue;
                    }
                    let heights = |lit| {
                        scene
                            .model
                            .meshes
                            .iter()
                            .filter(move |m| m.part == id && materials[m.material].is_lit == lit)
                            .flat_map(|m| m.vertices.iter().map(|v| v.position.y))
                    };
                    let backing = heights(true)
                        .reduce(f32::max)
                        .with_context(|| format!("Backing {id}"))?;
                    let gold = heights(false)
                        .reduce(f32::min)
                        .with_context(|| format!("Gold {id}"))?;
                    assert!(gold > backing + 0.9, "Logo piece {id}");
                }
            }
            for id in range {
                let mesh = scene
                    .model
                    .meshes
                    .iter()
                    .find(|m| m.part == id)
                    .context("Desk decal")?;
                assert_eq!(
                    scene.model.materials[mesh.material].blend,
                    capsule_model::material::BlendMode::Multiply
                );
            }
        }
        for id in ["pl0615", "pl000a"] {
            let borg = game.index.borg(&id.parse()?)?;
            assert!(!borg.shadows.is_empty());
            for s in borg.shadows {
                assert!(game.rules.definition().shadows.shapes.contains_key(&s.shape));
            }
        }
        Ok(())
    }
    #[test]
    fn every_gear_is_reachable_and_every_shot_has_a_source() -> Result<()> {
        let menu = layout()?;
        let mut reached = [false; 7];
        reached[0] = true;
        for _ in 0..7 {
            for (i, g) in menu.choices.iter().enumerate() {
                if reached[i] {
                    for &n in &g.next {
                        reached[n] = true;
                    }
                }
            }
        }
        assert!(reached.into_iter().all(|v| v));
        let opening: Opening = toml::from_str(include_str!(
            "../../../../content/definitions/screens/opening.toml"
        ))?;
        for step in opening.values.steps {
            if let Some(shot) = step.shot {
                assert!(opening.scenes.contains_key(&shot.scene));
            }
        }
        Ok(())
    }
}
