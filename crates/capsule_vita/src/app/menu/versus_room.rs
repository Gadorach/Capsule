//! Local Versus, using the camera and page order of vsel00. The Vita pad
//! occupies one place; the other three can be computers or closed.
use super::*;
use crate::game::versus::{Seats, Setup, TIMES};
use crate::render::screen::{self, Pieces};
use serde::Deserialize;
mod quarters;
use quarters::Names;

pub(super) enum Exit {
    Back,
    Quit,
    Quick,
    Play(Box<force_battle::Battle>),
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Page {
    Files,
    Join,
    Sides,
    Rules,
    Name,
    Forces,
    Seats,
    Computers,
    Stage,
}

impl Page {
    fn frame(self) -> u32 {
        match self {
            Self::Files => 15,
            Self::Join => 54,
            _ => 134,
        }
    }
}

#[derive(Deserialize)]
struct Part {
    piece: usize,
    place: [f32; 3],
}
#[derive(Deserialize)]
struct Hint {
    pages: u32,
    pieces: [i32; 4],
    place: [f32; 3],
}

pub(super) fn frames(i: usize) -> usize {
    match i {
        0
        | 4
        | 6
        | 11..=13
        | 18
        | 20..=25
        | 27..=37
        | 40
        | 43..=46
        | 48
        | 49
        | 54
        | 80..=86
        | 91
        | 99
        | 104
        | 159
        | 131
        | 136..=142 => 1,
        8 => 10,
        105 => 7,
        154 => 2,
        155 => 14,
        157 | 158 => 10,
        132..=135 => 3,
        42 => 14,
        98 => 5,
        130 => 43,
        _ => 0,
    }
}

fn at(x: f32, y: f32, z: f32) -> Affine3A {
    Affine3A::from_translation(Vec3::new(x, y, z))
}
fn size(x: f32, y: f32) -> Affine3A {
    Affine3A::from_scale(Vec3::new(x, y, 1.))
}

struct Room {
    art: Pieces,
    stand: Vec<Affine3A>,
    panel: Option<story::choice::Panel>,
    stages: Option<Pieces>,
    parts: Vec<Part>,
    numbers: Vec<Part>,
    hints: Vec<Hint>,
    spots: [[f32; 2]; 4],
    frame: u32,
    age: u32,
    page: Page,
    cursor: usize,
    rule: usize,
    seats: Seats,
    setup: Setup,
    names: Names,
    previous: Option<usize>,
    revisiting: Option<([u32; 2], usize)>,
}

impl Room {
    fn load(game: &Game, ui: &mut Ui, setup: Setup) -> Result<Self> {
        let file = Destination::Versus.load(game, ui)?;
        let device = file.pieces.get(40).context("Missing Versus stand")?;
        let stand = (0..=134)
            .map(|t| {
                device
                    .pose(&capsule_model::scene::PieceMoment {
                        animation: device.animations.first().map(|clip| (clip, t as f32)),
                        ..Default::default()
                    })
                    .joints[0]
            })
            .collect();
        let mut art = Pieces::sampled(file, frames, |i, n| match i {
            130 | 42 => [n as f32, 0., n as f32],
            155 => [n as f32; 3],
            _ => [0., n as f32, 0.],
        });
        art.reach(
            6,
            Vec3::new(0., -13.5934, -330.),
            opengl::perspective(41f32.to_radians(), ASPECT, 1., 6000.),
            Some(0.),
        );
        art.upload();
        let read = |name: &str| -> Result<Vec<Part>> {
            game.table(name)?
                .rows
                .iter()
                .map(|r| Ok(r.clone().try_into()?))
                .collect()
        };
        let parts = read("versus_board")?;
        let numbers = read("versus_numbers")?;
        ensure!(parts.len() == 8 && numbers.len() == 4, "Versus rule board");
        let hints = game
            .table("versus_hints")?
            .rows
            .iter()
            .map(|r| r.clone().try_into())
            .collect::<Result<Vec<_>, _>>()?;
        let mut spots = [[0.; 2]; 4];
        for (i, p) in spots.iter_mut().enumerate() {
            *p = game.field("versus_sides", i, "place")?.clone().try_into()?;
        }
        let mut seats = Seats::default();
        seats.forces[0] = setup.selected[0];
        Ok(Self {
            art,
            stand,
            panel: None,
            stages: None,
            parts,
            numbers,
            hints,
            spots,
            frame: 15,
            age: 0,
            page: Page::Files,
            cursor: 0,
            rule: 0,
            seats,
            setup,
            names: Names::new(game)?,
            previous: None,
            revisiting: None,
        })
    }

    fn go(&mut self, page: Page) {
        self.age = 0;
        self.page = page;
        checkpoint!("Versus: entering {page:?}");
        self.cursor = self.seats.player;
        if page == Page::Rules {
            self.rule = 0;
        }
    }
    fn controller(&self, stand: Affine3A, pad: Affine3A, view: Mat4, joined: bool) {
        let plug = stand * at(-84.09, 134.087, 206.14);
        let from = pad.transform_point3(Vec3::new(0., 12.766, -30.32));
        let along = Vec3::from(plug.translation) - from;
        let cable = Affine3A::from_scale_rotation_translation(
            Vec3::new(1., 1., along.length() / 881.9),
            glam::Quat::from_rotation_arc(Vec3::Z, along.normalize()),
            from,
        );
        self.art.draw(45, 0, cable, view, true);
        if joined {
            self.art.draw(46, 0, cable, view, true);
            let pos = pad.transform_point3(Vec3::Y * 88.);
            self.art.draw(49, 0, Affine3A::from_translation(pos), view, false);
        }
        self.art.draw(43, 0, pad, view, true);
        self.art.draw(44, 0, plug, view, true);
    }

    fn draw(&mut self, game: &Game, ui: &mut Ui) -> Result<()> {
        let goal = self.page.frame();
        self.frame = self
            .frame
            .saturating_add_signed((goal as i32 - self.frame as i32).signum());
        if self.frame == goal {
            self.age = self.age.saturating_add(1);
        }
        let cam = opengl::perspective(41f32.to_radians(), ASPECT, 1., 6000.);
        let tick = ui.frames as usize;
        if matches!(
            self.page,
            Page::Name | Page::Forces | Page::Seats | Page::Computers | Page::Stage
        ) {
            self.choices(game, ui, cam);
            return Ok(());
        }
        let mut moment = self.art.view(self.frame as f32)?;
        moment.field_of_view = 41.;
        let view = screen::camera(moment);
        ui.overlay([64, 128, 192, 255]);
        self.art.draw_except(0, 0, Affine3A::IDENTITY, view, true, &[1]);
        for x in [-6000., 0., 6000.] {
            for z in [-6000., 0.] {
                if x != 0. || z != 0. {
                    self.art.draw_except(0, 0, at(x, 0., z), view, true, &[1]);
                }
            }
        }
        for (id, y, z) in [
            (11, 1369.1851, -4462.),
            (18, 1369.407, -4463.),
            (12, 1369.1851, -4466.),
            (20, 1369.407, -4463.),
            (21, 1370.8, -4462.),
        ] {
            self.art.draw(
                id,
                0,
                at(0., y, z)
                    * size(
                        if matches!(id, 11 | 12 | 18) {
                            ASPECT * 0.75
                        } else {
                            1.
                        },
                        1.,
                    ),
                view,
                true,
            );
        }
        let stand = self.stand[self.frame as usize];
        self.art.draw(40, 0, stand, view, true);
        if self.frame >= 81 {
            for i in 0..4 {
                let id = if i == self.seats.player {
                    31
                } else if self.seats.closed[i] {
                    36
                } else {
                    35
                };
                let x = if i % 2 == 0 { -716.618 } else { 716.618 };
                let y = if i < 2 { 1913.2 } else { 830.5345 };
                self.art
                    .draw(id, 0, at(x * ASPECT * 0.75, y, -4459.), view, false);
            }
            if self.page == Page::Sides {
                let [x, y] = self.spots[self.cursor];
                let point = stand.transform_point3(Vec3::new(x * ASPECT * 0.75, y, 654.));
                let p = view.project_point3(point);
                let pose = if p.is_finite() && p.abs().max_element() <= 1. {
                    Affine3A::from_translation(point) * Affine3A::from_rotation_x(30f32.to_radians())
                } else {
                    at(
                        if self.cursor % 2 == 0 { -680. } else { 680. },
                        if self.cursor < 2 { 1820. } else { 860. },
                        -3230.,
                    ) * Affine3A::from_rotation_x(45f32.to_radians())
                };
                self.controller(stand, pose, view, true);
            }
            if self.frame >= 124 {
                self.art.draw(37, 0, at(0., 1400.803, -1685.3), view, true);
            }
        } else if self.page != Page::Files {
            let pad = stand * at(0., 68., 825.826) * Affine3A::from_rotation_y(-16.043f32.to_radians());
            self.controller(stand, pad, view, false);
        }
        screen::clear_depth();
        let (word, y) = match self.page {
            Page::Files => (22, 40.914),
            Page::Join => (23, 20.914),
            Page::Sides => (25, 81.914),
            Page::Rules => (24, 56.6732),
            _ => unreachable!(),
        };
        let age = self
            .age
            .saturating_sub(if self.page == Page::Rules { 8 } else { 0 });
        if self.page == Page::Rules {
            ui.veil([0, 0, 0, 145]);
            self.rules(cam);
        }
        if age != 0 {
            self.art
                .draw(word, 0, at(0., y, -270.) * word_beat(age), cam, false);
        }
        let bit = 1 << self.page as usize;
        for h in self.hints.iter().filter(|h| h.pages & bit != 0) {
            let [x, y, z] = h.place;
            let x = if self.page == Page::Rules {
                x
            } else {
                x * ASPECT * 0.75
            };
            let p = cam.project_point3(Vec3::new(x, y, z));
            let (cx, cy) = (480. * (1. + p.x), 272. * (1. - p.y));
            self.art
                .draw(h.pieces[3] as usize, 0, at(x, y, z) * size(0.4, 0.4), cam, false);
            self.art.draw(
                h.pieces[1] as usize,
                0,
                at(x + 7.4215, y, z) * size(0.5, 0.5),
                cam,
                false,
            );
            match h.pieces[2] {
                55 => ui.centred(cx, cy - 10., 16., "START", WHITE),
                65 => {
                    ui.rect([cx - 10., cy - 3., 20., 6.], WHITE);
                    ui.rect([cx - 3., cy - 10., 6., 20.], WHITE);
                }
                id => ui.pad_symbol(
                    cx,
                    cy,
                    match id {
                        59 => CIRCLE,
                        61 => TRIANGLE,
                        _ => CROSS,
                    },
                    if tick & 16 == 0 { 28. } else { 25. },
                ),
            }
        }
        if self.page == Page::Files {
            ui.prompt(44., 508., SQUARE, "Quick VS");
        }
        Ok(())
    }

    fn rules(&self, cam: Mat4) {
        let growth = ((self.age.saturating_sub(41) as f32) * 0.15).min(1.);
        let y = [13.25, -4.75, -34.75][self.rule];
        for i in [0, 6, 5, 7, 1, 2, 3, 4] {
            let part = &self.parts[i];
            let [mut x, mut py, z] = part.place;
            let mut id = part.piece;
            if i == 0 {
                self.art
                    .draw(id, self.age.min(42) as usize, at(x, py, z - 280.), cam, false);
                continue;
            }
            if growth == 0. {
                continue;
            }
            if i >= 5 {
                py = y;
            }
            if i == 7 && self.rule == 2 {
                id += 1;
                x = -15.;
            }
            let look = match i {
                1 if self.rule == 2 => 2,
                2..=4 if i - 2 != self.rule => 2,
                _ => 0,
            };
            let turn = if i == 5 {
                (-2.8125 * self.age as f32).to_radians()
            } else {
                0.
            };
            self.art.draw(
                id,
                look,
                at(x, py, z - 280.) * Affine3A::from_rotation_z(turn) * size(1., growth),
                cam,
                false,
            );
        }
        if growth == 0. {
            return;
        }
        for (i, value) in [self.setup.energy[0], self.setup.energy[1], TIMES[self.setup.time]]
            .into_iter()
            .enumerate()
        {
            let p = &self.numbers[i];
            let [x, y, _] = p.place;
            self.art
                .draw(p.piece, 0, at(x, y, -278.5) * size(1., growth), cam, false);
            if i == 2 && value == 0 {
                self.art.draw(
                    self.numbers[3].piece,
                    0,
                    at(x, y, -278.5) * size(1., growth),
                    cam,
                    false,
                );
            } else {
                let right = if i == 2 { -6.64304 } else { 94.2848 };
                for n in 0..=value.max(1).ilog10() {
                    self.art.draw(
                        8,
                        (value / 10u32.pow(n) % 10) as usize,
                        at(right - 8. * n as f32, y, -278.) * size(0.4, 0.4 * growth),
                        cam,
                        false,
                    );
                }
            }
        }
    }

    fn stage(&self, cam: Mat4) {
        let Some(art) = &self.stages else { return };
        let n = self.setup.stages.len() + 1;
        let chosen = self.setup.stage.unwrap_or(n - 1);
        self.art.draw(
            91,
            0,
            at(0., -44., -575.) * Affine3A::from_rotation_x(-70f32.to_radians()),
            cam,
            false,
        );
        for i in [-1, 1, 0] {
            let index = wrap(chosen, i, n);
            let id = self
                .setup
                .stages
                .get(index)
                .map_or(self.setup.random_stage, |s| s.number);
            let x = 300. * i as f32;
            let plate = at(x, 0., -485.6) * Affine3A::from_rotation_x(45f32.to_radians());
            art.draw(94, 0, plate, cam, false);
            art.draw(112 + id, 0, plate, cam, false);
            let turn = Affine3A::from_rotation_x(-45f32.to_radians());
            art.draw(95, 0, at(x, 20.3997, -471.664) * turn, cam, false);
            art.draw(96, id, at(x, 19.3476, -471.663) * turn, cam, false);
        }
    }
}

pub(super) fn run(
    menu: &mut Menu,
    game: &Game,
    pad: &mut Pad,
    ui: &mut Ui,
    audio: &mut Audio<'_>,
    mut fade: Fade,
) -> Result<Exit> {
    audio.music(&game.library, 21, 1.);
    let mut guest = story::Session::guest(game)?;
    let mut saved = false;
    let setup = Setup::new(game, guest.campaign.versus_file(game)?)?;
    let mut room = Room::load(game, ui, setup)?;
    checkpoint!("Versus: room ready");
    if let Some(battle) = menu.force_battle.take()
        && let Some(seats) = battle.seats
    {
        room.setup = battle.setup;
        room.seats = seats;
        if let Some(name) = battle.player_name {
            room.names.reset(game, &name);
        }
        room.frame = 134;
        room.go(Page::Rules);
        saved = battle.guest.is_none();
        if let Some(previous) = battle.guest {
            guest = *previous;
        }
    }
    #[cfg(all(feature = "preview", not(target_os = "vita")))]
    if std::env::var("CAPSULE_CAPTURE").as_deref() == Ok("versus_menu") {
        let mut keys = std::collections::VecDeque::new();
        for (ticks, b) in [
            (35, START),
            (80, CROSS),
            (118, DOWN),
            (1, TRIANGLE),
            (1, TRIANGLE),
            (1, UP),
            (1, START),
            (65, DOWN),
            (1, DOWN),
            (1, RIGHT),
            (8, CROSS),
        ] {
            keys.extend(std::iter::repeat_n(0, ticks));
            keys.push_back(b);
        }
        for b in [
            CROSS, CIRCLE, START, TRIANGLE, CIRCLE, SQUARE, RIGHT, CROSS, RIGHT, CROSS, DOWN, CROSS, RIGHT,
            CIRCLE, LEFT, CROSS, RIGHT, CROSS, CIRCLE, CROSS, CROSS, RIGHT, CIRCLE, CROSS, CROSS, RIGHT,
            CROSS,
        ] {
            keys.extend([0; 38]);
            keys.push_back(b);
        }
        pad.script = Some(keys);
    }
    let mut repeat = Repeat::default();
    let mut entering = true;
    loop {
        if std::mem::take(&mut entering) {
            fade.enter(ui, |ui, _| room.draw(game, ui))?;
            fade = Fade::Black(30);
            repeat = Repeat::default();
        }
        ui.begin();
        room.draw(game, ui)?;
        #[cfg(all(feature = "preview", not(target_os = "vita")))]
        if preview_capture() && matches!(room.age, 24 | 31 | 60 | 65) {
            screenshot(ui, &format!("room-{:?}-{}.ppm", room.page, room.age))?;
        }
        ui.finish();
        pad.read();
        let b = pad.pressed | repeat.read(pad);
        if b & QUIT != 0 {
            return Ok(Exit::Quit);
        }
        if room.age
            < match room.page {
                Page::Rules => 56,
                Page::Name | Page::Forces | Page::Stage => 16,
                Page::Computers => 8,
                _ => 0,
            }
        {
            continue;
        }
        if b & CIRCLE != 0 && !(room.page == Page::Name && !room.names.text.is_empty()) {
            audio.sound(123);
            match room.page {
                Page::Files => {
                    Fade::Black(30).leave(ui, |ui, _| room.draw(game, ui))?;
                    checkpoint!("Versus: returning to desk");
                    return Ok(Exit::Back);
                }
                Page::Join => room.go(Page::Files),
                Page::Sides => room.go(Page::Join),
                Page::Rules => {
                    if let Some((energy, time)) = room.revisiting.take() {
                        room.setup.energy = energy;
                        room.setup.time = time;
                        Fade::Black(30).leave(ui, |ui, _| room.draw(game, ui))?;
                        room.go(Page::Forces);
                        entering = true;
                    } else {
                        room.go(Page::Sides);
                    }
                }
                Page::Name => {
                    Fade::Black(30).leave(ui, |ui, _| room.draw(game, ui))?;
                    entering = true;
                    room.panel = None;
                    room.stages = None;
                    room.go(Page::Rules)
                }
                Page::Forces => room.go(Page::Name),
                Page::Seats | Page::Stage => room.go(Page::Forces),
                Page::Computers => {
                    room.seats.forces[room.cursor] = room.previous;
                    room.page = Page::Seats;
                    room.age = 0;
                }
            }
            continue;
        }
        if b == 0 || room.age == 0 {
            continue;
        }
        let step = i32::from(b & RIGHT != 0) - i32::from(b & LEFT != 0);
        let vertical = i32::from(b & DOWN != 0) - i32::from(b & UP != 0);
        let accept = b & (CROSS | START) != 0;
        match room.page {
            Page::Files => {
                if b & SQUARE != 0 {
                    Fade::Black(30).leave(ui, |ui, _| room.draw(game, ui))?;
                    return Ok(Exit::Quick);
                }
                if !accept {
                    continue;
                }
                saved = b & CROSS != 0;
                if saved {
                    Fade::Black(30).leave(ui, |ui, _| room.draw(game, ui))?;
                    entering = true;
                    match menu.select_for(game, pad, ui, audio, None) {
                        None => return Ok(Exit::Quit),
                        Some(false) => continue,
                        Some(true) => (),
                    }
                }
                let session = if saved {
                    menu.story.as_ref().context("Versus player")?
                } else {
                    &guest
                };
                room.setup = Setup::new(game, session.campaign.versus_file(game)?)?;
                room.stages = None;
                room.setup.stage = Some(0);
                checkpoint!("Versus: temporary box={}", !saved);
                room.names
                    .reset(game, if saved { &session.campaign.name } else { "PLAYER 1" });
                room.seats = Seats::default();
                room.seats.forces[0] = room.setup.selected[0];
                room.go(Page::Join);
            }
            Page::Join => {
                if !accept {
                    continue;
                }
                room.go(Page::Sides);
            }
            Page::Sides => {
                if step != 0 {
                    room.cursor ^= 1;
                }
                if vertical != 0 {
                    room.cursor ^= 2;
                }
                if b & START != 0 {
                    room.go(Page::Rules);
                } else if b & CROSS != 0 && !room.seats.move_to(room.cursor)
                    || b & TRIANGLE != 0 && !room.seats.toggle(room.cursor)
                {
                    audio.sound(125);
                    continue;
                }
            }
            Page::Rules => {
                if vertical != 0 {
                    room.rule = wrap(room.rule, vertical, 3);
                }
                if step != 0 {
                    if room.rule == 2 {
                        room.setup.time = (room.setup.time as i32 + step).clamp(0, 3) as usize;
                    } else {
                        let [lo, hi] = room.setup.limits;
                        let value = &mut room.setup.energy[room.rule];
                        *value = value
                            .saturating_add_signed(step * force_battle::amount(repeat.ticks))
                            .clamp(lo, hi);
                    }
                }
                if accept {
                    if room.revisiting.take().is_some() {
                        Fade::Black(30).leave(ui, |ui, _| room.draw(game, ui))?;
                        room.go(Page::Forces);
                        entering = true;
                        audio.sound(122);
                        continue;
                    }
                    Fade::Black(30)
                        .towards(ui, game, Some(Destination::Selector), |ui, _| room.draw(game, ui))?;
                    let session = if saved {
                        menu.story.as_ref().context("Versus player")?
                    } else {
                        &guest
                    };
                    room.panel = Some(story::choice::Panel::for_versus(
                        game,
                        &session.campaign.stock,
                        ui,
                    )?);
                    room.go(Page::Name);
                    entering = true;
                }
            }
            Page::Name => {
                if b & START != 0 {
                    if room.names.text.trim().is_empty() {
                        audio.sound(125);
                        continue;
                    }
                    room.go(Page::Forces);
                } else {
                    room.names.input(game, b);
                    audio.sound(if b & CIRCLE != 0 {
                        123
                    } else if b & CROSS != 0 {
                        122
                    } else {
                        119
                    });
                    continue;
                }
            }
            Page::Seats => {
                let col = if step == 0 {
                    room.cursor & 1
                } else {
                    usize::from(step > 0)
                };
                let row = if vertical == 0 {
                    room.cursor & 2
                } else {
                    2 * usize::from(vertical > 0)
                };
                if !room.seats.closed[col + row] {
                    room.cursor = col + row;
                }
                if accept {
                    if room.cursor == room.seats.player {
                        room.go(Page::Forces);
                    } else {
                        room.previous = room.seats.forces[room.cursor];
                        room.page = Page::Computers;
                        checkpoint!("Versus: choosing CPU in place {}", room.cursor);
                        room.age = 0;
                    }
                }
            }
            Page::Forces | Page::Computers => {
                let player = room.seats.player;
                let human = room.page == Page::Forces;
                if human && b & SQUARE != 0 {
                    room.go(Page::Seats);
                    audio.sound(122);
                    continue;
                }
                if human && b & SELECT != 0 {
                    Fade::Black(30).leave(ui, |ui, _| room.draw(game, ui))?;
                    room.revisiting = Some((room.setup.energy, room.setup.time));
                    room.go(Page::Rules);
                    entering = true;
                    continue;
                }
                if human && b & TRIANGLE != 0 {
                    let selected = room.seats.forces[player].map(|i| room.setup.forces[i].number - 1);
                    let limit = room.setup.energy[player % 2];
                    Fade::Black(30)
                        .towards(ui, game, Some(Destination::Editor), |ui, _| room.draw(game, ui))?;
                    let session = if saved {
                        menu.story.as_mut().context("Versus player")?
                    } else {
                        &mut guest
                    };
                    let panel = room.panel.take().context("Missing Versus panel")?;
                    let Some((panel, edited)) =
                        session.edit_versus(game, pad, ui, audio, selected, limit, panel)?
                    else {
                        return Ok(Exit::Quit);
                    };
                    room.panel = Some(panel);
                    audio.music(&game.library, 21, 1.);
                    let mut updated = Setup::new(game, session.campaign.versus_file(game)?)?;
                    let [lo, hi] = updated.limits;
                    updated.energy = room.setup.energy.map(|e| e.clamp(lo, hi));
                    updated.skill = room.setup.skill;
                    updated.time = room.setup.time;
                    updated.stage = room.setup.stage;
                    for spot in &mut room.seats.forces {
                        *spot = spot.and_then(|i| {
                            updated
                                .forces
                                .iter()
                                .position(|f| f.number == room.setup.forces[i].number)
                        });
                    }
                    room.setup = updated;
                    room.seats.forces[player] = room.setup.forces.iter().position(|f| f.number == edited + 1);
                    room.go(Page::Forces);
                    entering = true;
                    continue;
                }
                let seat = room.cursor;
                let selected = &mut room.seats.forces[seat];
                if step != 0 {
                    *selected = force_battle::next(*selected, room.setup.forces.len(), step);
                }
                if !human && b & (L | R) != 0 {
                    room.setup.skill =
                        wrap(room.setup.skill as usize, if b & L != 0 { -1 } else { 1 }, 16) as u32;
                }
                if accept {
                    if !room.affordable(seat) {
                        audio.sound(125);
                        continue;
                    }
                    if !human {
                        room.page = Page::Seats;
                        room.age = 0;
                    } else {
                        if let Some(invalid) = (0..4).find(|&i| !room.seats.closed[i] && !room.affordable(i))
                        {
                            room.go(Page::Seats);
                            room.cursor = invalid;
                            audio.sound(125);
                            continue;
                        }
                        match room.confirm(game, pad, ui, audio)? {
                            None => return Ok(Exit::Quit),
                            Some(false) => continue,
                            Some(true) => (),
                        }
                        if room.stages.is_none() {
                            room.stages = Some(force_battle::StagePanel::load(game, &room.setup)?);
                        }
                        room.go(Page::Stage);
                    }
                }
            }
            Page::Stage => {
                if step != 0 {
                    room.setup.stage = force_battle::next(room.setup.stage, room.setup.stages.len(), step);
                }
                if accept {
                    Fade::Black(30).leave(ui, |ui, _| room.draw(game, ui))?;
                    return Ok(Exit::Play(Box::new(force_battle::Battle::seated(
                        room.setup,
                        room.seats,
                        (!saved).then(|| Box::new(guest)),
                        room.names.text,
                    ))));
                }
            }
        }
        audio.sound(if accept { 122 } else { 119 });
    }
}
