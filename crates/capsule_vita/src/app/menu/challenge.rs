//! Challenge's first three pages share the drum and plate with Force Select.
//! Keep the selected squad (including a random draw) for the entire course.
use super::*;
use crate::render::screen::{Backdrop, Pieces, held};
use serde::Deserialize;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Page {
    Course,
    Players,
    Loading,
}

impl Page {
    fn bit(self) -> u32 {
        [8, 2, 1][self as usize]
    }
}

#[derive(Deserialize)]
struct Part {
    piece: i32,
    place: [f32; 3],
    #[serde(default)]
    pages: u32,
    #[serde(default)]
    turns: [i32; 2],
    #[serde(default)]
    turn: i32,
    size: Option<f32>,
}
#[derive(Deserialize)]
struct Hint {
    pages: u32,
    pieces: [i32; 4],
    x: f32,
}
struct Board {
    art: Pieces,
    back: Backdrop,
    words: Vec<Part>,
    hints: Vec<Hint>,
    courses: Vec<Part>,
    digits: Vec<Part>,
    prices: [[f32; 3]; 3],
    energy: [u32; 3],
    arrows: Vec<Part>,
    ways: [u32; 3],
    players: Vec<Part>,
    player_arrows: Vec<Part>,
    file: Vec<Part>,
    turns: [f32; 3],
    tick: u32,
    age: u32,
    ring: f32,
    chosen: Option<usize>,
    blink: u32,
    page: Page,
    pair: bool,
}

pub(super) fn frames(i: usize) -> usize {
    match i {
        0 | 1 | 4 | 11..=15 | 21..=23 | 25 | 33 | 34 | 43 | 54 | 82 | 83 | 86 | 159 => 1,
        3 => 10,
        35 | 36 | 91 | 132..=134 => 2,
        42 => 14,
        98 => 3,
        _ => 0,
    }
}

fn at(v: Vec3) -> Affine3A {
    Affine3A::from_translation(v)
}
fn scale(s: f32) -> Affine3A {
    Affine3A::from_scale(Vec3::splat(s))
}
fn rows<T: serde::de::DeserializeOwned>(game: &Game, name: &str, count: usize) -> Result<Vec<T>> {
    let table = game.table(name)?;
    ensure!(table.rows.len() == count, "Unexpected {name} layout");
    table.rows.iter().map(|r| Ok(r.clone().try_into()?)).collect()
}
fn three<T: serde::de::DeserializeOwned>(game: &Game, name: &str, field: &str) -> Result<[T; 3]> {
    let read = |i| -> Result<T> { Ok(game.field(name, i, field)?.clone().try_into()?) };
    Ok([read(0)?, read(1)?, read(2)?])
}

impl Board {
    fn load(game: &Game, ui: &mut Ui) -> Result<Self> {
        let mut scene = Destination::Challenge.load(game, ui)?;
        // These alpha plates have no depth writes. Their outline / backing
        // joints are later in the archive and one unit behind the lettering.
        scene.model.meshes.sort_by_key(|m| {
            (
                m.part,
                std::cmp::Reverse(if matches!(m.part, 1 | 35 | 36) { m.joint } else { 0 }),
            )
        });
        let back = Backdrop::prepare(&scene, 98, 120).context("Challenge backdrop")?;
        let mut art = Pieces::sampled(scene, frames, |i, n| match i {
            98 => [0., n as f32, 0.],
            42 => [n as f32, 0., n as f32],
            _ => [0., n as f32, 0.],
        });
        art.upload();
        Ok(Self {
            art,
            back,
            words: rows(game, "challenge_words", 4)?,
            hints: rows(game, "challenge_hints", 10)?,
            courses: rows(game, "challenge_course_parts", 9)?,
            digits: rows(game, "challenge_energy_digits", 2)?,
            prices: three(game, "challenge_energy_places", "place")?,
            energy: three(game, "challenge_energies", "energy")?,
            arrows: rows(game, "challenge_course_arrows", 5)?,
            ways: three(game, "challenge_ways", "parts")?,
            players: rows(game, "challenge_players", 8)?,
            player_arrows: rows(game, "challenge_player_arrows", 2)?,
            file: rows(game, "challenge_box", 2)?,
            turns: [0.; 3],
            tick: 0,
            age: 0,
            ring: -250.,
            chosen: None,
            blink: 0,
            page: Page::Course,
            pair: false,
        })
    }

    fn enter(&mut self, page: Page) {
        self.page = page;
        self.age = 0;
        self.chosen = None;
        self.ring = if page == Page::Course { -250. } else { -320. };
    }

    fn draw(&mut self, ui: &mut Ui, course: usize, leaving: u32) {
        self.tick = self.tick.wrapping_add(1);
        self.age = self.age.saturating_add(1);
        let cam = opengl::perspective(41f32.to_radians(), ASPECT, 1., 3000.);
        self.back.draw_look(
            &self.art,
            self.tick,
            opengl::perspective(41f32.to_radians(), 4. / 3., 1., 3000.),
            self.page as usize,
        );
        let bit = self.page.bit();
        for part in self.words.iter().filter(|p| p.pages & bit != 0) {
            self.art.draw(
                part.piece as usize,
                0,
                at(part.place.into()) * word_beat(self.age),
                cam,
                false,
            );
        }
        let slide = |t: u32| 0.85f32.powi(t.min(90) as i32);
        let arrival = slide(self.age);
        let away = 1. - slide(leaving);
        let ring_turn = Affine3A::from_rotation_z((-2.8125 * self.tick as f32).to_radians());
        let chosen = if self.page == Page::Course {
            course
        } else {
            usize::from(self.pair)
        };
        let active = self.age >= 16;
        if active && self.chosen != Some(chosen) {
            self.chosen = Some(chosen);
            self.blink = 32;
        } else {
            self.blink = self.blink.wrapping_add(1);
        }
        let blink = active && self.blink & if leaving != 0 { 2 } else { 32 } != 0;
        let angle = std::f32::consts::TAU / 65536.;
        match self.page {
            Page::Course => {
                if active {
                    self.ring += (-106. - self.ring) * 0.15;
                    let ring = &self.arrows[0];
                    let mut point = Vec3::from(ring.place);
                    point.x = self.ring + 106. * course as f32;
                    self.art.draw(
                        ring.piece as usize,
                        0,
                        at(point) * ring_turn * scale(ring.size.unwrap_or(1.)),
                        held(cam, course as f32 - 1.),
                        false,
                    );
                }
                for n in 0..3 {
                    let cam = held(cam, n as f32 - 1.);
                    let active = n == course;
                    self.turns[n] = (self.turns[n] + if active { 2. } else { 0.5 }) % 360.;
                    let shift = if active { arrival } else { arrival + away };
                    let base = Vec3::new((n as f32 - 1.) * 106., -40.6231 - 160. * shift, -350.);
                    for (j, p) in self.courses[n * 3..n * 3 + 3].iter().enumerate() {
                        let turn = Affine3A::from_rotation_z(p.turns[1] as f32 * angle)
                            * Affine3A::from_rotation_x(p.turns[0] as f32 * angle)
                            * Affine3A::from_rotation_y(if j == 1 { self.turns[n].to_radians() } else { 0. });
                        self.art.draw(
                            p.piece as usize,
                            usize::from(active && j == 2),
                            at(base + Vec3::from(p.place)) * turn,
                            cam,
                            true,
                        );
                    }
                    let price = base + Vec3::from(self.prices[n]);
                    let [plate, digit] = &self.digits[..] else {
                        unreachable!()
                    };
                    self.art.draw(
                        plate.piece as usize,
                        0,
                        at(price + Vec3::from(plate.place)) * scale(plate.size.unwrap_or(1.)),
                        cam,
                        false,
                    );
                    let value = self.energy[n].min(999999);
                    let last = value.max(1).ilog10();
                    for j in 0..=last {
                        let x = (last as f32 * 0.5 - j as f32) * 11.8114;
                        self.art.draw(
                            digit.piece as usize,
                            (value / 10u32.pow(j) % 10) as usize,
                            at(price + Vec3::from(digit.place) + Vec3::X * x),
                            cam,
                            false,
                        );
                    }
                }
                for (i, p) in self.arrows.iter().enumerate().skip(1) {
                    if self.ways[course] & (1 << i) == 0 || !blink {
                        continue;
                    }
                    let pos = Vec3::from(p.place);
                    let turn = Affine3A::from_rotation_z(p.turn as f32 * angle);
                    self.art.draw(
                        p.piece as usize,
                        0,
                        at(pos) * turn * scale(p.size.unwrap_or(1.)),
                        held(cam, pos.x / 106.),
                        false,
                    );
                }
            }
            Page::Players => {
                if active {
                    self.ring += (-112. - self.ring) * 0.15;
                    let ring = &self.player_arrows[0];
                    let mut point = Vec3::from(ring.place);
                    point.x = self.ring + 224. * chosen as f32;
                    self.art.draw(
                        ring.piece as usize,
                        0,
                        at(point) * ring_turn,
                        held(cam, 2. * chosen as f32 - 1.),
                        false,
                    );
                }
                for (i, p) in self.players.iter().enumerate() {
                    if p.piece < 0 {
                        continue;
                    }
                    let active = (i >= 4) == self.pair;
                    let cam = held(cam, if i >= 4 { 1. } else { -1. });
                    let base = Vec3::new(420. * arrival, if active { 0. } else { -235. * away }, -479.);
                    let lean = if active && i % 4 >= 2 {
                        10. * (self.age as f32 * 5.625).to_radians().sin()
                    } else {
                        0.
                    };
                    let pose = at(base + Vec3::from(p.place)) * Affine3A::from_rotation_z(lean.to_radians());
                    if !active && i % 4 == 0 {
                        self.art
                            .paint(p.piece as usize, 0, pose, cam, false, [1., 1., 1., 0.8]);
                    } else {
                        self.art.draw(
                            p.piece as usize,
                            usize::from(i % 4 == 1 && active),
                            pose,
                            cam,
                            i % 4 >= 2,
                        );
                    }
                }
                if blink {
                    let p = &self.player_arrows[1];
                    let turn = Affine3A::from_rotation_z(if self.pair { std::f32::consts::PI } else { 0. });
                    self.art.draw(
                        p.piece as usize,
                        0,
                        at(p.place.into()) * turn,
                        held(cam, p.place[0] / 112.),
                        false,
                    );
                }
                if self.pair {
                    ui.menu_word(362., 465., "Second controller unavailable");
                }
            }
            Page::Loading => {
                let base = Vec3::new(700. * (arrival - away), -139.585, -575.);
                for (i, p) in self.file.iter().enumerate() {
                    let (turn, look) = if i == 0 {
                        (Affine3A::from_rotation_x(-std::f32::consts::FRAC_PI_2), 1)
                    } else {
                        (
                            Affine3A::from_rotation_y((-1.40625 * self.tick as f32).to_radians()),
                            (self.tick as usize / 2) % 14,
                        )
                    };
                    self.art.draw(
                        p.piece as usize,
                        look,
                        at(base + Vec3::from(p.place)) * turn * scale(p.size.unwrap_or(1.)),
                        cam,
                        true,
                    );
                }
                // The retail subtitle is baked GameCube memory-card text.
                ui.menu_word(402., 175., "Choose a player or skip");
            }
        }
        for h in self.hints.iter().filter(|h| h.pages & bit != 0) {
            let x = if self.page == Page::Course {
                h.x
            } else {
                h.x * ASPECT * 0.75
            };
            let point = Vec3::new(x, -96.8047 - 24. * arrival, -297.);
            let pos = cam.project_point3(point);
            let (x, y) = (480. * (1. + pos.x), 272. * (1. - pos.y));
            self.art
                .draw(h.pieces[3] as usize, 0, at(point) * scale(0.4), cam, false);
            self.art.draw(
                h.pieces[1] as usize,
                0,
                at(point + Vec3::X * 7.4215) * scale(0.5),
                cam,
                false,
            );
            if h.pieces[2] == 55 {
                ui.centred(x, y - 10., 16., "START", WHITE);
            } else {
                ui.pad_symbol(
                    x,
                    y,
                    if h.pieces[2] == 59 { CIRCLE } else { CROSS },
                    if self.tick & 16 == 0 { 28. } else { 25. },
                );
            }
        }
    }
}

pub(super) fn run(
    menu: &mut Menu,
    game: &Game,
    pad: &mut Pad,
    ui: &mut Ui,
    audio: &mut Audio<'_>,
    mut shade: Fade,
) -> Result<Next> {
    audio.music(&game.library, 21, 1.);
    let mut board = Board::load(game, ui)?;
    let mut repeat = Repeat::default();
    let mut arriving = true;
    #[cfg(all(feature = "preview", not(target_os = "vita")))]
    if std::env::var("CAPSULE_CAPTURE").as_deref() == Ok("challenge") {
        pad.script = Some([0, START].into());
    }
    #[cfg(all(feature = "preview", not(target_os = "vita")))]
    if std::env::var("CAPSULE_CAPTURE").as_deref() == Ok("challenge_menu") {
        let mut script = std::collections::VecDeque::new();
        for b in [
            RIGHT, RIGHT, LEFT, CROSS, RIGHT, LEFT, CIRCLE, CROSS, CROSS, START,
        ] {
            script.extend([0; 32]);
            script.push_back(b);
        }
        script.extend([0, START, 0, CROSS]);
        script.extend([0; 18]);
        script.push_back(CROSS);
        script.extend([0; 92]);
        pad.script = Some(script);
    }
    loop {
        if std::mem::take(&mut arriving) {
            shade.enter(ui, |ui, _| {
                board.draw(ui, menu.course, 0);
                Ok(())
            })?;
            shade = Fade::Black(30);
        }
        ui.begin();
        board.draw(ui, menu.course, 0);
        #[cfg(all(feature = "preview", not(target_os = "vita")))]
        if preview_capture() && matches!(board.age, 31 | 60 | 90) {
            screenshot(ui, &format!("challenge-{:?}-{}.ppm", board.page, board.age))?;
        }
        ui.finish();
        pad.read();
        let b = pad.pressed | repeat.read(pad);
        if b & QUIT != 0 {
            return Ok(Next::Quit);
        }
        if board.age < 16 {
            continue;
        }
        if b & CIRCLE != 0 {
            audio.sound(123);
            match board.page {
                Page::Course => {
                    Fade::Black(30).leave(ui, |ui, t| {
                        board.draw(ui, menu.course, t);
                        Ok(())
                    })?;
                    checkpoint!("Challenge: returning to desk");
                    return Ok(Next::Back);
                }
                Page::Players => board.enter(Page::Course),
                Page::Loading => board.enter(Page::Players),
            }
            continue;
        }
        let before = (menu.course, board.pair);
        if b & (LEFT | RIGHT) != 0 {
            match board.page {
                Page::Course => {
                    menu.course = if b & LEFT != 0 {
                        menu.course.saturating_sub(1)
                    } else {
                        (menu.course + 1).min(2)
                    }
                }
                Page::Players => board.pair = b & RIGHT != 0,
                Page::Loading => (),
            }
        }
        if before != (menu.course, board.pair) {
            audio.sound(119);
        }
        if b & (CROSS | START) == 0 {
            continue;
        }
        if board.page == Page::Players && board.pair {
            audio.sound(125);
            continue;
        }
        audio.sound(122);
        let quick = board.page == Page::Course && b & START != 0;
        if quick {
            Fade::Black(32).leave(ui, |ui, t| {
                board.draw(ui, menu.course, t);
                Ok(())
            })?;
            menu.quick_force = None;
            return Ok(Next::Fight(None));
        }
        if board.page != Page::Loading {
            for t in 1..=16 {
                ui.begin();
                board.draw(ui, menu.course, t);
                ui.finish();
            }
            board.enter(if board.page == Page::Course {
                Page::Players
            } else {
                Page::Loading
            });
            continue;
        }
        let guest = b & START != 0;
        let limit = board.energy[menu.course];
        Fade::Black(30).towards(ui, game, guest.then_some(Destination::Selector), |ui, t| {
            board.draw(ui, menu.course, t);
            Ok(())
        })?;
        drop(board);
        let mut temporary;
        let session = if guest {
            temporary = story::Session::guest(game)?;
            Some(&mut temporary)
        } else {
            match menu.select_for(game, pad, ui, audio, Some(Destination::Selector)) {
                None => return Ok(Next::Quit),
                Some(false) => None,
                Some(true) => menu.story.as_mut(),
            }
        };
        if let Some(session) = session {
            let initial = session
                .campaign
                .stock
                .forces
                .iter()
                .position(|f| !f.slots.is_empty());
            match session.choose_for_match(game, pad, ui, audio, initial, Alternative::Random, limit)? {
                Next::Quit => return Ok(Next::Quit),
                Next::Back => (),
                Next::Fight(index) => {
                    let stock = &session.campaign.stock;
                    let (name, squad) = if let Some(i) = index {
                        (
                            stock.forces[i].name.clone(),
                            stock
                                .paid_at(i, limit)
                                .iter()
                                .map(|&id| stock.units[id].member())
                                .collect(),
                        )
                    } else {
                        let mut setup =
                            crate::game::versus::Setup::new(game, session.campaign.versus_file(game)?)?;
                        setup.energy[0] = limit;
                        setup.selected[0] = None;
                        let mut drawn = setup.squad(0, &mut fastrand::Rng::with_seed(micros()));
                        if drawn.is_empty() {
                            drawn.push(stock.units[0].member());
                        }
                        ("Random force".to_owned(), drawn)
                    };
                    menu.course_force = Some((name, squad));
                    return Ok(Next::Fight(index));
                }
            }
        }
        audio.music(&game.library, 21, 1.);
        board = Board::load(game, ui)?;
        board.enter(Page::Loading);
        arriving = true;
        repeat = Repeat::default();
    }
}
