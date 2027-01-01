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

#[derive(Deserialize)]
struct Screen<T> {
    values: T,
}
#[derive(Deserialize)]
struct Title {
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
}

fn layout() -> Result<Title> {
    Ok(
        toml::from_str::<Screen<Title>>(include_str!("../../../../content/definitions/screens/title.toml"))?
            .values,
    )
}
fn ranges(set: &Pieces, ranges: &[[usize; 2]], camera: Mat4) {
    for &[first, last] in ranges {
        for id in first..=last {
            set.show(id, camera);
        }
    }
}

pub(super) struct Desk {
    title: Pieces,
    layout: Title,
    tick: u32,
    targets: Vec<Vec<[Vec3; 3]>>,
    pointer: Pointer,
    sky_path: Vec<Affine3A>,
}

impl Desk {
    pub fn load(game: &Game) -> Result<Self> {
        let layout = layout()?;
        let mut title = screen::scene(&game.library, "stff.pzz")?;
        ensure!(title.pieces.len() >= 83, "Incomplete title scene");
        // The gold inlays occupy the very same plane as each rotor's
        // painted face. Lift only the inlay, along the desk normal.
        for mesh in &mut title.model.meshes {
            if matches!(mesh.part, 47 | 49) && !title.model.materials[mesh.material].is_lit {
                for v in &mut mesh.vertices {
                    v.position.y += 0.55;
                }
            }
        }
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
        let title = Pieces::new(title, |id| {
            if id == layout.cursor {
                layout.cursor_frame + 1
            } else {
                1
            }
        });
        Ok(Self {
            title,
            layout,
            tick: 0,
            targets,
            pointer: Pointer::default(),
            sky_path,
        })
    }

    pub fn direction(&self, current: usize, buttons: u32) -> usize {
        [UP, DOWN, LEFT, RIGHT]
            .iter()
            .position(|b| buttons & b != 0)
            .map_or(current, |i| self.layout.choices[current].next[i])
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
        if unsafe { menu_pointer(xy.as_mut_ptr()) } == 0 {
            let confirm = self.pointer.held && self.pointer.item.is_some();
            self.pointer = Pointer::default();
            return Ok(confirm);
        }
        let point = Vec2::from(xy);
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
        if let Some(i) = best {
            *selected = i;
        }
        let anchor = pixel(
            camera,
            self.title
                .place(self.layout.choices[*selected].gear)
                .translation
                .into(),
        );
        self.pointer.move_to(point, best, anchor);
        Ok(false)
    }

    fn room(&self, camera: Mat4, age: Option<u32>) {
        ranges(&self.title, &self.layout.room, camera);
        self.title.show(34, camera);
        let Some(age) = age else { return };
        for id in [28, 48, 49, 29, 30, 31, 32, 33, 47, 50, 12, 13, 14, 51, 52, 53, 54] {
            let screw = id >= 51;
            let delay = match id {
                51 => 0,
                52 => 24,
                53 => 16,
                54 => 8,
                12..=14 | 33 | 47 | 50 => 30,
                _ => 20,
            };
            if age < delay {
                continue;
            }
            let n = (age - delay).min(60) as f32;
            let mut y = if screw {
                (1000. - 8. * n - 0.75 * n * (n - 1.)).max(60.)
            } else {
                (1000. - 40. * n - 4. * n * (n - 1.)).max(0.)
            };
            let mut turn = match id {
                49 => self.tick as f32 * 0.75,
                47 => -(self.tick as f32) * 0.75,
                _ => 0.,
            };
            if screw {
                let step = age.saturating_sub(60).min(30) as f32;
                y -= step * 2.;
                if step < 30. {
                    turn -= 12. * step * (step + 1.);
                }
            } else if (12..18).contains(&(n as i32)) {
                y = [-40., 40., -20., 20., -10., 10.][n as usize - 12];
            }
            let place = Affine3A::from_translation(Vec3::Y * y)
                * self.title.place(id)
                * Affine3A::from_rotation_y(turn.to_radians());
            self.title.draw(id, 0, place, camera, true);
        }
    }

    pub fn show(&mut self, frame: f32, selected: Option<usize>) -> Result<()> {
        self.tick = self.tick.wrapping_add(1);
        let mut moment = self.title.view(frame)?;
        moment.field_of_view = self.layout.field_of_view;
        let camera = screen::camera(moment);
        self.room(camera, Some(200));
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
        if let Some(i) = selected {
            let g = &self.layout.choices[i];
            let centre = if self.pointer.held {
                self.pointer.position
            } else {
                pixel(camera, self.title.place(g.gear).translation.into())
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
            if !self.pointer.held || self.pointer.item.is_some() {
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
        checkpoint!("Opening: room");
        let lib = &game.library;
        match self.fight(game, ui, pad, audio) {
            Ok(Some(false)) => return Ok(false),
            Ok(Some(true)) => return Ok(true),
            Ok(None) => {}
            Err(error) => checkpoint!("Opening skipped: {error:#}"),
        }
        audio.music(lib, 29, 1.);
        Ok(true)
    }

    // A skipped opening starts the title music; a complete one hands it on.
    fn fight(
        &mut self,
        game: &Game,
        ui: &mut Ui,
        pad: &mut Pad,
        audio: &mut Audio<'_>,
    ) -> Result<Option<bool>> {
        let lib = &game.library;
        let opening: Opening = toml::from_str(include_str!(
            "../../../../content/definitions/screens/opening.toml"
        ))?;
        let values = opening.values;
        let room = Pieces::new(screen::scene(lib, "tl00_mdl.arc")?, |_| 1);
        let mut cameras = BTreeMap::<String, SceneCamera>::new();
        for shot in values.steps.iter().filter_map(|s| s.shot.as_ref()) {
            if !cameras.contains_key(&shot.scene) {
                let c = if shot.scene == "title" {
                    self.title.camera.clone()
                } else {
                    screen::scene(lib, &opening.scenes[&shot.scene].file)?.camera
                };
                cameras.insert(shot.scene.clone(), c.context("Missing opening camera")?);
            }
        }
        let mut effects = crate::render::Effects::shared(lib, &game.rules)?;
        let mut frame_fx = Frame::default();
        let mut figures = BTreeMap::new();
        for (kind, name) in values.borgs {
            figures.insert(
                kind,
                Actor {
                    figure: Figure::load(game, &name)?,
                    visible: false,
                    left: 0,
                    ribbon: Vec::new(),
                    spark: None,
                    last_mark: 0,
                },
            );
        }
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
        for (index, step) in values.steps.iter().enumerate() {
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
            checkpoint!("Opening shot {index} ticks={duration}");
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
                let camera = screen::camera(moment);
                ranges(&room, &values.shadows, camera);
                self.room(camera, (stage >= 9).then_some(age));
                ranges(&room, &values.room, camera);
                if index < 2 {
                    let sky = self.sky_path[frame as usize] * Affine3A::from_scale(Vec3::new(1.03, 1., 1.));
                    if stage == 1 || t < 10 {
                        self.title.draw(65, 0, self.title.place(65), camera, false);
                    }
                    self.title.draw(55, 0, sky, camera, true);
                    if stage == 1 && t < 60 {
                        ui.overlay([0, 0, 0, 255 - (t * 255 / 60) as u8]);
                    }
                }
                let fx = &mut frame_fx.visuals;
                fx.pieces.clear();
                fx.places.clear();
                fx.trails.clear();
                for Actor {
                    figure,
                    visible,
                    left,
                    ribbon,
                    spark,
                    last_mark,
                } in figures.values_mut()
                {
                    if *visible {
                        let step = *left as f32 / 10.;
                        let scale = if *left > 0 {
                            Vec3::new(step, 5. - 4. * step, step)
                        } else {
                            Vec3::ONE
                        };
                        let place = Affine3A::from_scale(scale);
                        let unit = figure.borg.unit();
                        let mark = unit.state().body.sequence.mark;
                        if mark == 3 && *last_mark != 3 {
                            let origin = unit.pose().placement.inverse() * unit.pose().joint(Some(0));
                            *spark = Some((0, origin.translation.into()));
                        }
                        *last_mark = mark;
                        fx.opening_figure(unit, place, self.tick as usize, ribbon, *spark);
                        if let Some((age, _)) = spark {
                            *age += 1;
                        }
                        figure.draw(camera, place);
                        if *left > 0 {
                            *left -= 1;
                            if *left == 0 {
                                *visible = false;
                            }
                        } else if figure.borg.unit().state().body.sequence.mark == 1 {
                            *left = 10;
                            audio.sound(242);
                        }
                    }
                    if stage <= 3 {
                        figure.borg.advance(Affine3A::IDENTITY)?;
                    }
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
                    if (120..150).contains(&age) {
                        ui.overlay([255, 255, 255, ((150 - age) * 8) as u8]);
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
                }
                #[cfg(all(feature = "preview", not(target_os = "vita")))]
                if t == duration / 2 {
                    capture(ui, &format!("intro-{index}"), true)?;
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
    fn menu_pointer(xy: *mut f32) -> i32;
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
