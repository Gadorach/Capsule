//! The desk keeps the box and the current force separate. Only instance
//! numbers move; two copies of the same borg can have different experience.
use super::*;
use crate::{
    campaign::{Campaign, Stock},
    render::screen::{self, Pieces},
};
mod lists;
mod manage;
mod touch;

#[derive(Default, PartialEq, Copy, Clone)]
enum Focus {
    #[default]
    Box,
    Ring,
}

#[derive(Default)]
struct Hand {
    focus: Focus,
    cell: usize,
    slot: usize,
    held: Option<usize>,
    incoming: Option<usize>,
    list_order: Option<lists::SortOrder>,
    finger: Option<touch::Finger>,
}
impl Hand {
    fn item(&self, s: &Stock) -> Option<usize> {
        if self.incoming.is_some() {
            return self.incoming;
        }
        match self.focus {
            Focus::Box => s.box_ids.get(self.cell),
            Focus::Ring => s.slots().get(self.held.unwrap_or(self.slot)),
        }
        .copied()
    }
    fn clamp(&mut self, s: &Stock) {
        self.cell = self.cell.min(s.box_ids.len().saturating_sub(1));
        self.slot = self.slot.min(s.slots().len().saturating_sub(1));
    }
    fn free(&self) -> bool {
        self.held.is_none() && self.incoming.is_none()
    }
    // Project both the slot order and the energy cutoff before committing
    // a move. Cancelling leaves the saved force untouched.
    fn projection<'a>(&self, s: &'a Stock) -> std::borrow::Cow<'a, [usize]> {
        if self.free() {
            return std::borrow::Cow::Borrowed(s.slots());
        }
        let mut slots = s.slots().to_vec();
        let id = match self.held {
            Some(from) => slots.remove(from),
            None => self.incoming.unwrap(),
        };
        slots.insert(self.slot, id);
        std::borrow::Cow::Owned(slots)
    }
    fn take(&mut self, s: &Stock, id: usize) -> bool {
        let Some(cell) = s.box_ids.iter().position(|&n| n == id) else {
            return false;
        };
        if s.slots().contains(&id) || s.slots().len() >= 30 {
            return false;
        }
        self.cell = cell;
        self.focus = Focus::Ring;
        self.slot = s.slots().len();
        self.incoming = Some(id);
        true
    }
    fn input(&mut self, s: &mut Stock, b: u32) -> bool {
        let horizontal = i32::from(b & RIGHT != 0) - i32::from(b & LEFT != 0);
        let vertical = i32::from(b & DOWN != 0) - i32::from(b & UP != 0);
        if let Some(id) = self.incoming {
            if b & CIRCLE != 0 {
                self.incoming = None;
                self.focus = Focus::Box;
                self.clamp(s);
            } else if b & CROSS != 0 {
                if !s.insert(id, self.slot) {
                    return false;
                }
                self.incoming = None;
            } else {
                self.slot = wrap(self.slot, horizontal + vertical, s.slots().len() + 1);
            }
            return true;
        }
        if b & (L | R) != 0 {
            s.active = wrap(s.active, if b & R != 0 { 1 } else { -1 }, s.forces.len());
            self.slot = 0;
            self.held = None;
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
            if b & CROSS != 0 {
                let Some(id) = self.item(s) else { return false };
                // Pick up a copy before choosing its position. Copies that
                // already belong to this force live on the wheel.
                if let Some(i) = s.slots().iter().position(|&n| n == id) {
                    self.slot = i;
                    self.focus = Focus::Ring;
                    return true;
                }
                return self.take(s, id);
            }
            let count = s.box_ids.len().max(1);
            self.cell = self.cell.min(count - 1);
            if horizontal != 0 {
                self.cell = wrap(self.cell, horizontal, count);
            }
            if vertical != 0 {
                let step = 5;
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
    targets: std::cell::RefCell<Vec<(glam::Vec2, touch::Hit)>>,
    deck: Pieces,
    icons: Pieces,
    font: capsule_model::text::TextFile,
    selected_name: std::cell::RefCell<Option<(String, crate::render::letters::Letters)>>,
    offsets: Vec<Vec3>,
    limit: u32,
}
fn place(p: Vec3) -> Affine3A {
    Affine3A::from_translation(p)
}
impl Desk {
    fn load(game: &Game, limit: u32) -> Result<Self> {
        let mut deck = Pieces::sampled(
            screen::scene(&game.library, "deck00_mdl.arc")?,
            |i| match i {
                0..=3 | 6 | 8 | 124 | 125 | 149 | 162 => 1,
                11..=17 | 172 => 26,
                18..=31 | 36..=56 | 77..=84 | 106 | 107 | 153..=157 | 161 | 165 | 166 | 169 | 170 => 3,
                57..=76 | 87 => 5,
                85 | 133 | 134 | 137..=147 | 151 | 158..=160 | 163 => 1,
                89 | 164 => 30,
                148 => 2,
                7 => 11,
                9 | 10 | 150 => 10,
                _ => 0,
            },
            |i, n| match i {
                11..=17 | 172 => [0., 0., n as f32],
                _ => [0., n as f32, 0.],
            },
        );
        deck.upload();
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
        ensure!(!game.library.palettes.is_empty(), "Missing garage palette");
        Ok(Self {
            targets: Default::default(),
            font: collection::text_file(game, "msg00.mdt")?,
            selected_name: Default::default(),
            deck,
            icons,
            offsets,
            limit,
        })
    }
    fn draw(&self, game: &Game, c: &Campaign, h: &Hand, ui: &mut Ui) {
        let s = &c.stock;
        let slots = h.projection(s);
        let mut targets = self.targets.borrow_mut();
        targets.clear();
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
        // Scroll the lower rows above the Vita button strip.
        let scroll = (h.cell % 40 / 5).saturating_sub(4) as f32 * 40.;
        let base = Vec3::new(-65. - 200. * (group % 5) as f32, 0., -25. - scroll);
        self.deck.draw(0, 0, place(base), camera, true);
        self.deck
            .draw(1, 0, place(Vec3::new(0., 0., -200.)), camera, true);
        self.deck.draw(2, 0, place(base), camera, true);
        for (n, &id) in s.box_ids.iter().enumerate().skip(group * 40).take(80) {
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
            let [x, y] = screen(p);
            targets.push((glam::Vec2::new(x, y - 13.), touch::Hit::Box(n)));
            if let Some(n) = slots.iter().position(|&i| i == id) {
                ui.rect([x - 14., y - 28., 28., 24.], DARK);
                ui.centred(x, y - 27., 20., &(n + 1).to_string(), BLUE);
            } else if !h.finger.is_some_and(|f| f.dragging(touch::Hit::Box(n))) {
                icon(id, p, 0.4);
            }
            if h.focus != Focus::Ring && h.cell == n {
                ui.rect([x - 29., y + 1., 58., 4.], GOLD);
            }
        }
        let hub = Vec3::new(647., 0., -255.);
        self.deck.draw(6, 0, place(hub), camera, true);
        let first = h.slot.saturating_sub(2);
        let paid = s.paid_count(&slots, self.limit);
        for n in 0..30 {
            let p = hub + self.offsets[(30 + n - first) % 30];
            let [x, y] = screen(p);
            if x > 1010. {
                continue;
            }
            targets.push((glam::Vec2::new(x, y - 10.), touch::Hit::Ring(n)));
            let selected = h.focus == Focus::Ring && h.slot == n;
            self.deck
                .draw(7, if selected { 10 } else { n % 10 }, place(p), camera, true);
            if let Some(&id) = slots.get(n) {
                if !h.finger.is_some_and(|f| f.dragging(touch::Hit::Ring(n))) {
                    icon(id, p, 0.5);
                }
                let colour = if selected && !h.free() {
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
        if let Some(f) = h.finger {
            f.draw(s, camera, icon, ui);
        }
        let title = match h.focus {
            Focus::Box => "BOX",
            Focus::Ring => "ORDER",
        };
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
            &format!("{} / 30 slots      {} ready", slots.len(), paid),
            BLUE,
        );
        ui.centred(
            834.,
            19.,
            31.,
            &format!(
                "{} / {} GF",
                s.cost() + h.incoming.map_or(0, |i| s.units[i].cost),
                self.limit
            ),
            if paid < slots.len() {
                [255, 116, 73, 255]
            } else {
                GOLD
            },
        );
        ui.rect([0., 438., 960., 106.], DARK);
        if let Some(i) = h.item(s) {
            let unit = &s.units[i];
            let name = &game.index.entries[&unit.borg].name;
            let x = if name.is_ascii() { 480. } else { 650. };
            if !name.is_ascii() {
                ui.overlay([0; 4]);
                let mut label = self.selected_name.borrow_mut();
                if label.as_ref().is_none_or(|(old, _)| old != name) {
                    *label = Some((name.clone(), collection::letters(game, &self.font, name, 34)));
                }
                if let Some((_, words)) = label.as_ref() {
                    words.draw(usize::MAX, [128., 444.], 1., 20.);
                }
            }
            let name = if name.is_ascii() { name.as_str() } else { "" };
            ui.centred(
                x,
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
            Focus::Box => {
                "Drag borgs to the wheel       Cross   Pick up       Square   Store       Triangle   Order"
            }
            Focus::Ring if !h.free() => "D-pad   Move       Cross   Place       Circle   Cancel",
            Focus::Ring => "Cross   Pick up       Square   Remove       Triangle   Box",
        };
        ui.centred(480., 479., 24., commands, WHITE);
        ui.centred(
            480.,
            510.,
            22.,
            if h.free() {
                "Select   Storage    Right stick   Up: Details / Down: Menu    Start   Rename    Circle   Save"
            }else{
                "Choose a slot in the force"
            },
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
    open(game, pad, ui, audio, c, limit, false)
}

pub(super) fn make_room(
    game: &Game,
    pad: &mut Pad,
    ui: &mut Ui,
    audio: &mut Audio<'_>,
    c: &mut Campaign,
    parts: bool,
) -> Result<bool> {
    open(game, pad, ui, audio, c, c.energy, parts)
}

fn open(
    game: &Game,
    pad: &mut Pad,
    ui: &mut Ui,
    audio: &mut Audio<'_>,
    c: &mut Campaign,
    limit: u32,
    crystals: bool,
) -> Result<bool> {
    ui.message("Force Edit", "Loading the box and the force ring...");
    audio.music(&game.library, 6, 1.);
    let desk = Desk::load(game, limit)?;
    let mut hand = Hand::default();
    if crystals && !desk.browse(game, c, &mut hand, lists::Page::Crystals, pad, ui, audio)? {
        return Ok(false);
    }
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
    let mut stick_ready = false;
    loop {
        pad.read();
        let mut b = pad.pressed | repeat.read(pad);
        if b == 0 {
            match desk.touch(&mut hand, &mut c.stock) {
                touch::Action::Button(button) => b = button,
                touch::Action::Moved => audio.sound(122),
                touch::Action::Refused => audio.sound(125),
                touch::Action::None => (),
            }
        } else {
            hand.finger = None;
        }
        if b & QUIT != 0 {
            return Ok(false);
        }
        if b & CIRCLE != 0 && hand.free() {
            if c.stock.forces.iter().all(|f| f.slots.is_empty()) {
                audio.sound(125);
                if !desk.warn_empty(game, c, &hand, pad, ui)? {
                    return Ok(false);
                }
                repeat = Repeat::default();
                continue;
            }
            audio.sound(123);
            return Ok(true);
        }
        if (95..=161).contains(&pad.look[1]) {
            stick_ready = true;
        }
        if stick_ready && hand.free() && (pad.look[1] < 55 || pad.look[1] > 201) {
            stick_ready = false;
            if pad.look[1] > 201 {
                audio.sound(122);
                if !desk.manage(game, c, &mut hand, pad, ui, audio)? {
                    return Ok(false);
                }
            } else if let Some(index) = hand.item(&c.stock) {
                audio.sound(122);
                if !collection::sheet::inspect(game, &c.stock, index, pad, ui, audio, &desk.font)? {
                    return Ok(false);
                }
            } else {
                audio.sound(125);
            }
            repeat = Repeat::default();
            continue;
        }
        if hand.free() && b & SELECT != 0 {
            audio.sound(119);
            if !desk.browse(game, c, &mut hand, lists::Page::Warehouse, pad, ui, audio)? {
                return Ok(false);
            }
            repeat = Repeat::default();
            stick_ready = false;
        } else if hand.free() && hand.focus == Focus::Box && b & SQUARE != 0 {
            if let Some(id) = hand.item(&c.stock) {
                if !desk.store(game, c, &mut hand, id, pad, ui, audio) {
                    return Ok(false);
                }
            } else {
                audio.sound(125);
            }
        } else if hand.free() && b & START != 0 {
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
pub(super) fn capture(game: &Game, ui: &mut Ui, audio: &mut Audio<'_>) -> Result<()> {
    let mut c = Campaign::new(game, 4)?;
    let desk = Desk::load(game, c.energy)?;
    let mut hand = Hand::default();
    c.stock.units[1].level = 2;
    c.stock.units[1].experience = 37;
    // Exercise the same projection and press / move / release path as a
    // finger on the panel. Edits stay local to this capture.
    {
        let mut trial = c.clone();
        let mut cursor = Hand::default();
        for (from, to, order) in [
            ([202., 156.], [790., 344.], &[0, 1][..]),
            ([267., 156.], [766., 278.], &[0, 1, 2][..]),
            ([790., 344.], [850., 400.], &[1, 0, 2][..]),
            ([766., 278.], [450., 265.], &[1, 0][..]),
        ] {
            ui.begin();
            desk.draw(game, &trial, &cursor, ui);
            ui.finish();
            for point in [from, to] {
                let _ = desk.point(&mut cursor, &mut trial.stock, Some(point.into()));
            }
            ui.begin();
            desk.draw(game, &trial, &cursor, ui);
            screenshot(ui, "garage-drag.ppm")?;
            ui.finish();
            let _ = desk.point(&mut cursor, &mut trial.stock, None);
            ensure!(
                trial.stock.slots() == order,
                "Touch {from:?} to {to:?}: {:?}, wanted {order:?}",
                trial.stock.slots()
            );
        }
        checkpoint!("Force Edit: projected touch pickup, order and return passed");
    }
    for (name, popup) in [
        ("force", manage::Popup::force(game, &c.stock, Some(0))),
        (
            "confirm",
            manage::Popup::confirm("Discard this copy permanently?".into()),
        ),
        ("tribes", manage::Popup::tribes(Some(12))),
    ] {
        for frame in [5, 25] {
            ui.begin();
            desk.draw(game, &c, &hand, ui);
            popup.draw(&desk.deck, ui, 25, frame);
            screenshot(ui, &format!("garage-{name}-{frame}.ppm"))?;
            ui.finish();
        }
    }
    lists::capture(game, &desk, &c, ui)?;
    let mut empty = c.clone();
    empty.stock.disband();
    let mut warning = Pad {
        script: Some([0; 30].into_iter().chain([CROSS]).collect()),
        ..Default::default()
    };
    ensure!(
        desk.warn_empty(game, &empty, &hand, &mut warning, ui)?,
        "Empty force warning"
    );
    // Each popup ignores input for ten opening ticks and folds for eight.
    let pad = |selections: &[&[u32]], tail: &[u32]| {
        let mut script = std::collections::VecDeque::new();
        for selection in selections {
            script.extend([0; 10]);
            for &b in *selection {
                script.extend([0, b]);
            }
            script.extend([0; 8]);
        }
        script.extend(tail);
        Pad {
            script: Some(script),
            ..Default::default()
        }
    };
    let mut menu = |h: &mut Hand, c: &mut Campaign, mut p: Pad| -> Result<()> {
        ensure!(desk.manage(game, c, h, &mut p, ui, audio)?, "Force menu");
        Ok(())
    };
    menu(&mut hand, &mut c, pad(&[&[DOWN, DOWN, CROSS]], &[]))?;
    ensure!(c.stock.active == 1 && c.stock.slots() == [0], "Copy force");
    menu(
        &mut hand,
        &mut c,
        pad(&[&[DOWN, CROSS]], &[0, CROSS, 0, CROSS, 0, START]),
    )?;
    ensure!(c.stock.forces[1].name == "AA", "Rename copy");
    menu(
        &mut hand,
        &mut c,
        pad(&[&[DOWN, DOWN, DOWN, CROSS], &[CROSS]], &[]),
    )?;
    ensure!(c.stock.slots() == [0], "Decline disband");
    menu(
        &mut hand,
        &mut c,
        pad(&[&[DOWN, DOWN, DOWN, CROSS], &[UP, CROSS]], &[]),
    )?;
    ensure!(
        c.stock.slots().is_empty() && c.stock.forces[0].slots == [0],
        "Disband copy"
    );
    let mut roster = vec![0, SQUARE];
    roster.extend([0; 11]);
    roster.push(CROSS);
    roster.extend([0; 9]);
    roster.push(CROSS);
    menu(&mut hand, &mut c, pad(&[&[CROSS]], &roster))?;
    ensure!(
        hand.incoming == Some(1) && hand.projection(&c.stock).as_ref() == [1] && c.stock.slots().is_empty(),
        "Placement preview"
    );
    ensure!(
        hand.incoming == Some(1) && hand.input(&mut c.stock, CROSS) && c.stock.slots() == [1],
        "Sorted pickup"
    );
    menu(&mut hand, &mut c, pad(&[&[UP, UP, CROSS], &[UP, CROSS]], &[]))?;
    ensure!(
        c.stock.slots().is_empty() && c.stock.stored == [1],
        "Store assigned"
    );
    let mut restore = pad(&[], &[0, SQUARE, 0, CIRCLE]);
    ensure!(
        desk.browse(
            game,
            &mut c,
            &mut hand,
            lists::Page::Warehouse,
            &mut restore,
            ui,
            audio
        )?,
        "Retrieve"
    );
    ensure!(
        c.stock.stored.is_empty() && c.stock.box_ids.last() == Some(&1) && c.stock.units[1].experience == 37,
        "Stored instance"
    );
    // Selecting a row in a filtered, sorted list must act on that copy.
    let mut filtered = vec![0, SQUARE];
    filtered.extend(pad(&[&[UP, CROSS], &[DOWN, CROSS]], &[0, CROSS]).script.unwrap());
    let mut select = pad(&[], &filtered);
    ensure!(
        desk.browse(
            game,
            &mut c,
            &mut hand,
            lists::Page::Roster,
            &mut select,
            ui,
            audio
        )? && hand.incoming == Some(1),
        "Tribe filter"
    );
    ensure!(
        hand.input(&mut c.stock, CIRCLE) && c.stock.slots().is_empty(),
        "Cancel pickup"
    );
    // No is the default; a separate, explicit Yes discards only the
    // hovered instance. This runs in a cloned preview campaign.
    let mut trial = c.clone();
    let mut cursor = Hand {
        cell: 2,
        ..Default::default()
    };
    for confirm in [false, true] {
        let mut buttons = pad(
            &[&[UP, CROSS], if confirm { &[UP, CROSS] } else { &[CROSS] }],
            &[],
        );
        ensure!(
            desk.manage(game, &mut trial, &mut cursor, &mut buttons, ui, audio)?,
            "Discard prompt"
        );
        ensure!(
            trial.stock.units.len() == if confirm { 2 } else { 3 },
            "Discard decision"
        );
    }
    ensure!(
        trial.stock.units[1].borg.as_str() == "pl0100" && trial.stock.forces[0].slots == [0],
        "Wrong instance removed"
    );
    c.stock.crystals.push(("pl0006".parse()?, "normal".into(), 1));
    for confirm in [false, true] {
        let mut script = vec![0, CROSS];
        script.extend(
            pad(
                &[&[CROSS], if confirm { &[UP, CROSS] } else { &[CROSS] }],
                &[0, CIRCLE],
            )
            .script
            .unwrap(),
        );
        let mut input = Pad {
            script: Some(script.into()),
            ..Default::default()
        };
        ensure!(
            desk.browse(
                game,
                &mut c,
                &mut hand,
                lists::Page::Crystals,
                &mut input,
                ui,
                audio
            )?,
            "Crystal list"
        );
        ensure!(c.stock.crystals.is_empty() == confirm, "Discard confirmation");
    }
    checkpoint!(
        "Force Edit: copy, rename, cancel, disband, sorted and filtered pickup, storage, retrieval, borg and crystal discard passed"
    );
    Ok(())
}

#[cfg(all(feature = "preview", not(target_os = "vita")))]
pub(super) fn capture_page(game: &Game, ui: &mut Ui, name: &str) -> Result<()> {
    let mut c = Campaign::new(game, 1)?;
    let desk = Desk::load(game, c.energy)?;
    let mut h = Hand::default();
    for b in [
        RIGHT, CROSS, CROSS, TRIANGLE, RIGHT, CROSS, CROSS, UP, UP, CROSS, DOWN, CROSS,
    ] {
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
