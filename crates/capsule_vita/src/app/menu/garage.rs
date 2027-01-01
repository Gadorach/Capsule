//! The desk keeps the box and the current force separate. Only instance
//! numbers move; two copies of the same borg can have different experience.
use super::*;
use crate::{
    campaign::{Campaign, Stock},
    render::screen::{self, Pieces},
};

#[derive(Default, PartialEq, Copy, Clone)]
enum Focus {
    #[default]
    Box,
    Ring,
    Warehouse,
    Crystals,
}

#[derive(Default)]
struct Hand {
    focus: Focus,
    cell: usize,
    slot: usize,
    held: Option<usize>,
}
impl Hand {
    fn item(&self, s: &Stock) -> Option<usize> {
        match self.focus {
            Focus::Box => s.box_ids.get(self.cell),
            Focus::Ring => s.slots().get(self.slot),
            Focus::Warehouse => s.stored.get(self.cell),
            Focus::Crystals => None,
        }
        .copied()
    }
    fn input(&mut self, s: &mut Stock, b: u32) -> bool {
        let horizontal = i32::from(b & RIGHT != 0) - i32::from(b & LEFT != 0);
        let vertical = i32::from(b & DOWN != 0) - i32::from(b & UP != 0);
        if b & (L | R) != 0 {
            s.active = wrap(s.active, if b & R != 0 { 1 } else { -1 }, s.forces.len());
            self.slot = 0;
            self.held = None;
        } else if b & SELECT != 0 {
            self.focus = match self.focus {
                Focus::Box | Focus::Ring => Focus::Warehouse,
                Focus::Warehouse => Focus::Crystals,
                Focus::Crystals => Focus::Box,
            };
            self.held = None;
            self.cell = 0;
        } else if b & TRIANGLE != 0 {
            self.focus = if self.focus == Focus::Box {
                Focus::Ring
            } else {
                Focus::Box
            };
            self.cell = self.cell.min(s.box_ids.len().saturating_sub(1));
            self.held = None;
        } else if self.focus == Focus::Ring {
            if b & CIRCLE != 0 {
                self.held = None;
            } else if b & SQUARE != 0 {
                self.held = None;
                if !s.remove(self.slot) {
                    return false;
                }
            } else if b & CROSS != 0 {
                if let Some(from) = self.held.take() {
                    return s.reorder(from, self.slot);
                }
                if self.slot >= s.slots().len() {
                    return false;
                }
                self.held = Some(self.slot);
            } else {
                self.slot = wrap(self.slot, horizontal + vertical, s.slots().len().max(1));
            }
        } else {
            if b & SQUARE != 0 {
                if self.focus == Focus::Crystals || !s.transfer(self.focus == Focus::Warehouse, self.cell) {
                    return false;
                }
            } else if b & CROSS != 0 {
                if self.focus != Focus::Box {
                    return false;
                }
                let Some(id) = self.item(s) else { return false };
                if let Some(i) = s.slots().iter().position(|&n| n == id) {
                    s.remove(i);
                } else if !s.insert(id, s.slots().len()) {
                    return false;
                }
            }
            let count = match self.focus {
                Focus::Box => s.box_ids.len(),
                Focus::Warehouse => s.stored.len(),
                _ => s.crystals.len(),
            }
            .max(1);
            self.cell = self.cell.min(count - 1);
            if horizontal != 0 {
                self.cell = wrap(self.cell, horizontal, count);
            }
            if vertical != 0 {
                let step = if self.focus == Focus::Crystals { 8 } else { 5 };
                let column = self.cell % step;
                let rows = (count - 1 - column) / step + 1;
                self.cell = column + step * wrap(self.cell / step, vertical, rows);
            }
        }
        self.slot = self.slot.min(s.slots().len().saturating_sub(1));
        true
    }
}
struct Desk {
    deck: Pieces,
    icons: Pieces,
    offsets: Vec<Vec3>,
    limit: u32,
}
fn place(p: Vec3) -> Affine3A {
    Affine3A::from_translation(p)
}
impl Desk {
    fn load(game: &Game, limit: u32) -> Result<Self> {
        let deck = Pieces::new(screen::scene(&game.library, "deck00_mdl.arc")?, |i| match i {
            0..=3 | 6 | 8 | 124 | 125 | 149 | 162 => 1,
            7 => 11,
            9 | 10 | 150 => 10,
            _ => 0,
        });
        let icons = Pieces::new(screen::scene(&game.library, "unitall_mdl.arc")?, |_| 1);
        let mut offsets = Vec::new();
        for i in 0..30 {
            let radius = game
                .field("garage_ring_radii", i, "radius")?
                .as_float()
                .context("Ring radius")? as f32;
            let angle = game
                .field("garage_ring_angles", i, "angle")?
                .as_integer()
                .context("Ring angle")? as f32
                * std::f32::consts::TAU
                / 65536.;
            offsets.push(Vec3::new(
                -386. + radius - 106. * angle.cos(),
                7.5,
                106. * angle.sin(),
            ));
        }
        Ok(Self {
            deck,
            icons,
            offsets,
            limit,
        })
    }
    fn draw(&self, game: &Game, c: &Campaign, h: &Hand, ui: &mut Ui) {
        let s = &c.stock;
        let camera = opengl::perspective(30f32.to_radians(), ASPECT, 20., 2500.)
            * view::look_at_mat4(Vec3::new(0., 475., 32.), Vec3::new(0., -480., -570.), Vec3::Y);
        let screen = |p: Vec3| {
            let v = camera.project_point3(p);
            [480. * (1. + v.x), 272. * (1. - v.y)]
        };
        let tilt = Affine3A::from_rotation_x(-1.008);
        let icon = |i: usize, p: Vec3, size: f32| {
            if let Some(n) = s.units[i].icon {
                self.icons.draw(
                    n,
                    0,
                    place(p) * tilt * Affine3A::from_scale(Vec3::splat(size)),
                    camera,
                    false,
                );
            }
        };
        let group = h.cell / 40;
        // Scroll the lower rows above the Vita button strip. Reuse the
        // five groups on the desk for each block of 200 in storage.
        let scroll = (h.cell % 40 / 5).saturating_sub(4) as f32 * 40.;
        let base = Vec3::new(-65. - 200. * (group % 5) as f32, 0., -25. - scroll);
        self.deck.draw(0, 0, place(base), camera, true);
        self.deck
            .draw(1, 0, place(Vec3::new(0., 0., -200.)), camera, true);
        self.deck.draw(2, 0, place(base), camera, true);
        let ids = if h.focus == Focus::Warehouse {
            &s.stored
        } else {
            &s.box_ids
        };
        for (n, &id) in ids.iter().enumerate().skip(group * 40).take(80) {
            let x = ((group % 5 + n / 40 - group) * 5 + n % 5) as f32;
            let y = (n % 40 / 5) as f32;
            let p = base + Vec3::new(-140. + 40. * x, 0., -315. + 40. * y);
            if screen(p)[1] < 85. || screen(p)[1] > 468. {
                continue;
            }
            if h.cell == n && h.focus != Focus::Ring {
                self.deck
                    .draw(124, 0, place(p + Vec3::new(0., 1., -15.)), camera, false);
            }
            icon(id, p, 0.4);
            let [x, y] = screen(p);
            if let Some(n) = s.slots().iter().position(|&i| i == id) {
                ui.rect([x + 11., y - 21., 24., 22.], DARK);
                ui.centred(x + 23., y - 20., 18., &(n + 1).to_string(), GOLD);
            }
            if h.focus != Focus::Ring && h.cell == n {
                ui.rect([x - 29., y + 1., 58., 4.], GOLD);
            }
        }
        let hub = Vec3::new(647., 0., -255.);
        self.deck.draw(6, 0, place(hub), camera, true);
        let first = h.slot.saturating_sub(2);
        let paid = s.paid(self.limit).len();
        for n in 0..30 {
            let p = hub + self.offsets[(30 + n - first) % 30];
            let [x, y] = screen(p);
            if x > 1010. {
                continue;
            }
            let selected = h.focus == Focus::Ring && h.slot == n;
            self.deck
                .draw(7, if selected { 10 } else { n % 10 }, place(p), camera, true);
            if let Some(&id) = s.slots().get(n) {
                icon(id, p, 0.5);
                let colour = if h.held == Some(n) {
                    BLUE
                } else if n >= paid {
                    [255, 92, 50, 255]
                } else {
                    GOLD
                };
                ui.rect([x - 20., y - 5., 26., 23.], DARK);
                ui.centred(x - 7., y - 4., 19., &(n + 1).to_string(), colour);
            }
            if selected {
                ui.rect([x - 31., y + 19., 62., 4.], GOLD);
            }
        }
        let title = match h.focus {
            Focus::Box => "BOX",
            Focus::Ring => "ORDER",
            Focus::Warehouse => "WAREHOUSE",
            Focus::Crystals => "DATA CRYSTALS",
        };
        if h.focus == Focus::Crystals {
            ui.rect([16., 98., 928., 346.], DARK);
            if s.crystals.is_empty() {
                ui.centred(480., 245., 32., "No Data Crystals", WHITE);
            }
            for (n, (id, colour, part)) in s.crystals.iter().skip(h.cell / 8 * 8).take(8).enumerate() {
                let name = &game.index.entries[id].name;
                let name = if name.is_ascii() { name } else { id.as_str() };
                ui.text(
                    122.,
                    115. + n as f32 * 39.,
                    28.,
                    &format!("{name}      {colour}      Part {part}"),
                    if n == h.cell % 8 { GOLD } else { WHITE },
                );
            }
        }
        ui.rect([0., 0., 960., 76.], DARK);
        ui.text(24., 6., 32., title, GOLD);
        ui.text(
            25.,
            42.,
            22.,
            &format!(
                "{}/{}",
                if h.focus == Focus::Ring {
                    h.slot + 1
                } else {
                    h.cell + 1
                },
                match h.focus {
                    Focus::Warehouse => 2000,
                    Focus::Crystals => 1000,
                    Focus::Ring => 30,
                    _ => 200,
                }
            ),
            BLUE,
        );
        ui.centred(
            480.,
            6.,
            32.,
            &format!(
                "L    Force {:02}    {}    R",
                s.active + 1,
                s.forces[s.active].name
            ),
            WHITE,
        );
        ui.centred(
            480.,
            43.,
            22.,
            &format!("{} / 30 slots      {} ready", s.slots().len(), paid),
            BLUE,
        );
        ui.centred(
            834.,
            19.,
            31.,
            &format!("{} / {} GF", s.cost(), self.limit),
            if paid < s.slots().len() {
                [255, 116, 73, 255]
            } else {
                GOLD
            },
        );
        ui.rect([0., 438., 960., 106.], DARK);
        if let Some(i) = h.item(s) {
            let unit = &s.units[i];
            let name = &game.index.entries[&unit.borg].name;
            let name = if name.is_ascii() { name } else { unit.borg.as_str() };
            ui.centred(
                480.,
                442.,
                29.,
                &format!(
                    "{name}     {}      Lv. {}     {} EXP     {} GF",
                    unit.colour,
                    unit.level + 1,
                    unit.experience,
                    unit.cost
                ),
                GOLD,
            );
        }
        let commands = match h.focus {
            Focus::Box => "Cross   Add / remove       Square   Store       Triangle   Order",
            Focus::Ring if h.held.is_some() => "D-pad   Move       Cross   Place       Circle   Cancel",
            Focus::Ring => "Cross   Pick up       Square   Remove       Triangle   Box",
            Focus::Warehouse => "Square   Retrieve       Triangle   Box",
            Focus::Crystals => "Triangle   Box",
        };
        ui.centred(480., 479., 24., commands, WHITE);
        ui.centred(
            480.,
            510.,
            22.,
            "Select   Storage    Right stick up   Details    Start   Rename    Circle   Save and return",
            BLUE,
        );
    }
}

pub(super) fn edit(
    game: &Game,
    pad: &mut Pad,
    ui: &mut Ui,
    audio: &mut Audio<'_>,
    c: &mut Campaign,
) -> Result<bool> {
    edit_with_limit(game, pad, ui, audio, c, c.energy)
}

pub(super) fn edit_with_limit(
    game: &Game,
    pad: &mut Pad,
    ui: &mut Ui,
    audio: &mut Audio<'_>,
    c: &mut Campaign,
    limit: u32,
) -> Result<bool> {
    ui.message("Force Edit", "Loading the box and the force ring...");
    audio.music(&game.library, 6, 1.);
    let desk = Desk::load(game, limit)?;
    let mut hand = Hand::default();
    if c.begun && c.builds_force && !c.learned_force && c.level == 0 {
        let mut lesson = lesson::Lesson::force(game)?;
        for _ in 0..40 {
            pad.read();
            if pad.pressed & QUIT != 0 {
                return Ok(false);
            }
            if pad.pressed & START != 0 {
                break;
            }
            ui.begin();
            desk.draw(game, c, &hand, ui);
            ui.finish();
        }
        if !lesson.show(
            pad,
            ui,
            |ui| desk.draw(game, c, &hand, ui),
            |clip| audio.send(clip),
        )? {
            return Ok(false);
        }
        c.learned_force = true;
    }
    let mut repeat = Repeat::default();
    let mut inspecting = false;
    loop {
        pad.read();
        let b = pad.pressed | repeat.read(pad);
        if b & QUIT != 0 {
            return Ok(false);
        }
        if b & CIRCLE != 0 && hand.held.is_none() {
            audio.sound(123);
            return Ok(true);
        }
        let up = pad.look[1] < 55;
        if up && !inspecting && hand.held.is_none() {
            inspecting = true;
            if hand.focus == Focus::Crystals && hand.cell < c.stock.crystals.len() {
                audio.sound(122);
                if !collection::sheet::inspect_crystal(game, &c.stock, hand.cell, pad, ui, audio)? {
                    return Ok(false);
                }
                repeat = Repeat::default();
            } else if let Some(index) = hand.item(&c.stock) {
                audio.sound(122);
                if !collection::sheet::inspect(game, &c.stock, index, pad, ui, audio)? {
                    return Ok(false);
                }
                repeat = Repeat::default();
            } else {
                audio.sound(125);
            }
            continue;
        }
        if pad.look[1] > 95 {
            inspecting = false;
        }
        if b & START != 0 {
            if !story::enter_name(&mut c.stock.forces[c.stock.active].name, pad, ui, "Force name") {
                return Ok(false);
            }
        } else if b != 0 {
            let accepted = hand.input(&mut c.stock, b);
            audio.sound(if !accepted {
                125
            } else if b & CROSS != 0 {
                122
            } else {
                119
            });
        }
        ui.begin();
        desk.draw(game, c, &hand, ui);
        ui.finish();
    }
}

#[cfg(all(feature = "preview", not(target_os = "vita")))]
pub(super) fn capture_page(game: &Game, ui: &mut Ui, name: &str) -> Result<()> {
    let mut c = Campaign::new(game, 1)?;
    let desk = Desk::load(game, c.energy)?;
    let mut h = Hand::default();
    for b in [RIGHT, CROSS, RIGHT, CROSS, TRIANGLE, CROSS, DOWN, CROSS] {
        ensure!(h.input(&mut c.stock, b), "Garage input");
    }
    ensure!(c.stock.slots() == [1, 0, 2], "Garage order");
    ui.begin();
    desk.draw(game, &c, &h, ui);
    screenshot(ui, &format!("{name}.ppm"))?;
    ui.finish();
    if name == "garage" {
        let mut lesson = lesson::Lesson::force(game)?;
        lesson.show(&mut Pad::default(), ui, |ui| desk.draw(game, &c, &h, ui), |_| {})?;
    }
    Ok(())
}
