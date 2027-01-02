//! The desk keeps the box and the current force separate. Only instance
//! numbers move; two copies of the same borg can have different experience.
use super::*;
use crate::{
    campaign::{Campaign, Stock},
    render::screen::{self, Pieces},
};
mod board;
mod cursor;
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
    cursor: Option<cursor::Cursor>,
}
impl Hand {
    fn item(&self, s: &Stock) -> Option<usize> {
        if let Some(c) = self.cursor {
            return c.item(s);
        }
        if self.free()
            && let Some(f) = self.finger
        {
            return f.carried(s).or_else(|| match f.over? {
                touch::Hit::Box(i) => s.box_ids.get(i).copied(),
                touch::Hit::Ring(i) => s.slots().get(i).copied(),
                _ => None,
            });
        }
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
        self.held.is_none() && self.incoming.is_none() && self.cursor.is_none_or(|c| c.source.is_none())
    }
    fn carrying(&self, stock: &Stock) -> Option<usize> {
        if self.free() {
            self.finger.and_then(|f| f.carried(stock))
        } else {
            self.item(stock)
        }
    }
    fn over_ring(&self) -> bool {
        self.finger.map_or(self.focus == Focus::Ring, |f| {
            matches!(f.over, Some(touch::Hit::Ring(_)))
        })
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
                self.slot = wrap(self.slot, horizontal - vertical, s.slots().len() + 1);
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
                if !s.remove(self.held.take().unwrap_or(self.slot)) {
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
                self.slot = wrap(self.slot, horizontal - vertical, s.slots().len().max(1));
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
pub(super) struct Desk {
    targets: std::cell::RefCell<Vec<(glam::Vec2, touch::Hit)>>,
    deck: Pieces,
    ring_light: Option<usize>,
    icons: Pieces,
    font: capsule_model::text::TextFile,
    names: std::cell::RefCell<Vec<(String, crate::render::letters::Letters)>>,
    board: board::Board,
    tools: options::Tools,
    limit: u32,
}
fn place(p: Vec3) -> Affine3A {
    Affine3A::from_translation(p)
}

// The desktop samples the disc material tracks on every desk tick.
// The wall advances 0.6 units through 60; the box cursor and ring light
// advance one through 100, and the slot glow advances 1.25 through 100.
const BOX_TICKS: usize = 100;
const SLOT_TICKS: usize = 80;
const PULSE_TICKS: usize = 32;
const PULSE_LOOKS: usize = PULSE_TICKS / 2 + 1;

// A sine cycle visits the same colours on the return trip. Store only
// the samples between its two extrema, preserving the slow turn there.
fn pulse_look(index: usize) -> f32 {
    let angle = index as f32 * std::f32::consts::TAU / PULSE_TICKS as f32;
    0.5 - 0.5 * angle.cos()
}

// On the disc, the scrolling light is the last surface of piece 6. Keep
// all the other wheel geometry once. The duplicate piece uses the same
// skeleton, joint indices and material tracks, with just that last mesh.
fn split_ring_light(scene: &mut capsule_model::scene::SceneFile) -> Option<usize> {
    let piece = scene.pieces.get(6)?;
    let mesh = scene.model.meshes.iter_mut().rev().find(|m| m.part == 6)?;
    let animation = piece.animations.first()?.material(mesh.material)?;
    if animation.layers.is_empty() {
        return None;
    }
    let id = scene.pieces.len();
    scene.pieces.push(piece.clone());
    mesh.part = id;
    Some(id)
}

const EYE: Vec3 = Vec3::new(0., 475., 32.);
const FOCUS: Vec3 = Vec3::new(0., -480., -570.);

fn desk_camera() -> Mat4 {
    opengl::perspective(30f32.to_radians(), ASPECT, 20., 2500.) * view::look_at_mat4(EYE, FOCUS, Vec3::Y)
}

impl Desk {
    fn fade(
        &self,
        game: &Game,
        c: &Campaign,
        hand: &Hand,
        ui: &mut Ui,
        leaving: bool,
        ticks: u32,
    ) -> Result<()> {
        Fade::Black(ticks).play(ui, leaving, |ui, _| {
            self.draw(game, c, hand, ui);
            Ok(())
        })
    }

    pub(super) fn frames(i: usize) -> usize {
        match i {
            0 | 2 | 3 | 8 | 33 | 128 | 129 | 132 | 149 | 162 => 1,
            1 | 123 | 124 => BOX_TICKS,
            6 => 1,
            125 => SLOT_TICKS,
            4 | 5 => PULSE_LOOKS,
            130 | 131 | 173 => 2,
            171 => 21 * PULSE_LOOKS,
            11..=17 | 172 => 26,
            18..=31 | 36..=56 | 77..=84 | 106 | 107 | 153..=157 | 161 | 165 | 166 | 169 | 170 => 3,
            57..=76 | 87 => 5,
            85 | 86 | 133 | 134 | 137..=147 | 151 | 158..=160 | 163 | 167 | 168 | 174 => 1,
            89 | 164 => 30,
            148 => 2,
            7 => 11,
            9 | 10 | 34 | 126 | 150 => 10,
            90..=99 => 1,
            _ => 0,
        }
    }

    fn prepare_deck(mut scene: capsule_model::scene::SceneFile) -> (Pieces, Option<usize>) {
        let ring_light = split_ring_light(&mut scene);
        // On the crystal panel the long orange divider is a separate
        // joint behind the rounded plate. Both are alpha surfaces.
        // The search gears' white circles also sit behind their hubs.
        // Leave the rest of the archive in its original order.
        // Draw each trigger shell before its L/R letter, as on the keyboard.
        for id in [133, 158, 159, 163] {
            let meshes = &mut scene.model.meshes;
            if let Some(first) = meshes.iter().position(|m| m.part == id) {
                let count = meshes[first..].iter().take_while(|m| m.part == id).count();
                meshes[first..first + count].sort_by_key(|m| {
                    if id != 133 {
                        usize::MAX - m.joint
                    } else {
                        usize::from(scene.model.materials[m.material].layers.is_empty())
                    }
                });
            }
        }
        let mut deck = Pieces::sampled_lit(
            scene,
            |i| {
                if Some(i) == ring_light {
                    BOX_TICKS
                } else {
                    Self::frames(i)
                }
            },
            |i, n| match i {
                11..=17 | 172 => [0., 0., n as f32],
                171 => [0., pulse_look(n % PULSE_LOOKS), (n / PULSE_LOOKS) as f32],
                4 | 5 => [0., pulse_look(n), 0.],
                1 => [0., n as f32 * 0.6, 0.],
                125 => [0., n as f32 * 1.25, 0.],
                _ => [0., n as f32, 0.],
            },
            // Sample the title's diffuse and ambient tracks per page.
            // Baking only its first light leaves the orange and green
            // headers with Search's blue highlight.
            &[4, 5],
            &[78, 153, 154],
        );
        lists::fit(&mut deck);
        (deck, ring_light)
    }

    fn load(
        game: &Game,
        stock: &Stock,
        limit: u32,
        ui: &mut Ui,
        previous: Option<Pieces>,
        tools: options::Tools,
    ) -> Result<Self> {
        let board = board::Board::load(game)?;
        // Stored copies can be retrieved without leaving the editor. Only
        // the opt-in picker can add a previously unowned borg here.
        let mut needed: std::collections::BTreeSet<_> = stock.units.iter().filter_map(|u| u.icon).collect();
        if tools.picker {
            needed.extend(game.index.icons.values().copied());
        }
        let ((deck, ring_light), icons) =
            with_miniatures(game, Destination::Editor.name(), needed, previous, || {
                let (mut deck, ring_light) = Self::prepare_deck(Destination::Editor.load(game, ui)?);
                deck.upload();
                Ok((deck, ring_light))
            })?;
        ensure!(!game.library.palettes.is_empty(), "Missing garage palette");
        Ok(Self {
            targets: Default::default(),
            font: collection::text_file(game, "msg00.mdt")?,
            names: Default::default(),
            deck,
            ring_light,
            icons,
            board,
            tools,
            limit,
        })
    }
    fn draw(&self, game: &Game, c: &Campaign, h: &Hand, ui: &mut Ui) {
        let s = &c.stock;
        let slots = self.preview_slots(h, s);
        let pose = self
            .board
            .advance(s.active, h.cursor.map_or(h.slot, |c| c.wheel), ui.frames);
        #[cfg(vita_debugger)]
        let begin = micros();
        ui.overlay([0, 45, 87, 255]);
        let mut targets = self.targets.borrow_mut();
        targets.clear();
        let camera = desk_camera();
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
        let scroll = h.scroll();
        let base = Vec3::new(-65. - scroll.x, 0., -25. - scroll.y);
        self.deck.draw(0, 0, place(base), camera, true);
        self.deck
            .draw(1, pose.light(), place(Vec3::new(0., 0., -200.)), camera, true);
        self.deck.draw(2, 0, place(base), camera, true);
        let mut pointer = None;
        let carried = h.drag().and_then(|f| f.carried(s));
        let first = (scroll.x / 200.) as usize * 40;
        let range = if h.cursor.is_some() {
            first.saturating_sub(40)..first + 120
        } else {
            first..first + 80
        };
        for (n, &id) in s.box_ids.iter().enumerate().take(range.end).skip(range.start) {
            let x = (n / 40 * 5 + n % 5) as f32;
            let y = (n % 40 / 5) as f32;
            let p = base + Vec3::new(-140. + 40. * x, 0., -315. + 40. * y);
            let [x, y] = screen(p);
            if !(60. ..=515.).contains(&y) || !(-45. ..=1005.).contains(&x) {
                continue;
            }
            if h.highlight(touch::Hit::Box(n)) {
                self.deck.draw(
                    124,
                    pose.light(),
                    place(p + Vec3::new(0., 1., -15.)),
                    camera,
                    false,
                );
                pointer = Some(p);
            }
            targets.push((glam::Vec2::new(x, y - 13.), touch::Hit::Box(n)));
            if let Some(n) = slots.iter().position(|&i| i == id) {
                self.tag(n + 1, p - Vec3::Z * 5., camera, false);
            } else if carried != Some(id) {
                if s.is_new(crate::campaign::Pick::Borg(id)) {
                    self.deck
                        .draw(123, pose.light(), place(p - Vec3::Z * 15.), camera, false);
                }
                icon(id, p, 0.4);
            }
        }
        if h.over_ring() {
            ui.overlay([0, 0, 0, 76]);
        }
        screen::clear_depth();
        let cost = match &slots {
            std::borrow::Cow::Borrowed(_) => s.cost(),
            std::borrow::Cow::Owned(ids) => ids.iter().map(|&id| s.units[id].cost).sum(),
        };
        drop(targets);
        #[cfg(vita_debugger)]
        let grid = micros();
        let wheel = self.wheel(game, s, h, &slots, pose, camera);
        #[cfg(vita_debugger)]
        let ring = micros();
        let cursor = h
            .point()
            .map(|p| touch::on_board(camera, p))
            .or(wheel)
            .or(pointer);
        self.panels(game, s, h, pose, cursor, cost, ui);
        // The raised glove can reach the title when returning a borg to
        // the first row. Keep the whole pickup in front of the desk.
        screen::clear_depth();
        self.draw_hand(s, h, pose, camera, cursor);
        #[cfg(vita_debugger)]
        self.board.sample([grid - begin, ring - grid, micros() - ring]);
    }
}

pub(super) fn standalone(
    game: &Game,
    pad: &mut Pad,
    ui: &mut Ui,
    audio: &mut Audio<'_>,
    c: &mut Campaign,
    tools: options::Tools,
) -> Result<bool> {
    Ok(open(game, pad, ui, audio, c, c.energy, false, None, tools)?.is_some())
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
    Ok(open(game, pad, ui, audio, c, limit, false, None, Default::default())?.is_some())
}

pub(super) fn from_selector(
    game: &Game,
    pad: &mut Pad,
    ui: &mut Ui,
    audio: &mut Audio<'_>,
    c: &mut Campaign,
    limit: u32,
    icons: Pieces,
) -> Result<Option<Pieces>> {
    open(
        game,
        pad,
        ui,
        audio,
        c,
        limit,
        false,
        Some(icons),
        Default::default(),
    )
}

pub(super) fn make_room(
    game: &Game,
    pad: &mut Pad,
    ui: &mut Ui,
    audio: &mut Audio<'_>,
    c: &mut Campaign,
    parts: bool,
) -> Result<bool> {
    Ok(open(game, pad, ui, audio, c, c.energy, parts, None, Default::default())?.is_some())
}

fn open(
    game: &Game,
    pad: &mut Pad,
    ui: &mut Ui,
    audio: &mut Audio<'_>,
    c: &mut Campaign,
    limit: u32,
    crystals: bool,
    previous: Option<Pieces>,
    tools: options::Tools,
) -> Result<Option<Pieces>> {
    blackout(ui);
    audio.music(&game.library, 6, 1.);
    #[cfg(vita_debugger)]
    let load = micros();
    let return_to = previous.is_some().then_some(Destination::Selector);
    let desk = Desk::load(game, &c.stock, limit, ui, previous, tools)?;
    #[cfg(vita_debugger)]
    checkpoint!(
        "Force Edit: loaded {} copies in {} us",
        c.stock.units.len(),
        micros() - load
    );
    let mut hand = Hand::default();
    if crystals && !desk.browse(game, c, &mut hand, lists::Page::Crystals, pad, ui, audio)? {
        return Ok(None);
    }
    desk.fade(game, c, &hand, ui, false, 30)?;
    if c.begun && c.builds_force && !c.learned_force && c.level == 0 {
        let mut lesson = lesson::Lesson::force(game)?;
        for _ in 0..40 {
            pad.read();
            if pad.pressed & QUIT != 0 {
                return Ok(None);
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
            return Ok(None);
        }
        c.learned_force = true;
    }
    let mut repeat = Repeat::default();
    let mut stick_ready = false;
    loop {
        pad.read();
        let mut b = pad.pressed | repeat.digital(pad);
        let motion = stick(pad.axes[0], pad.axes[1]);
        if motion != glam::Vec2::ZERO || !(60..=196).contains(&pad.look[0]) || hand.cursor.is_some() {
            hand.finger = None;
            desk.move_cursor(&mut hand, &c.stock, motion, pad.look[0], ui.frames);
        }
        if b == 0 && motion == glam::Vec2::ZERO {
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
            return Ok(None);
        }
        if let Some(accepted) = hand.cursor_input(&mut c.stock, b) {
            audio.sound(if !accepted {
                125
            } else if b & CIRCLE != 0 {
                123
            } else {
                122
            });
            b = 0;
        }
        if b & CIRCLE != 0 && hand.free() {
            if c.stock.forces.iter().all(|f| f.slots.is_empty()) {
                audio.sound(125);
                if !desk.warn_empty(game, c, &hand, pad, ui)? {
                    return Ok(None);
                }
                repeat = Repeat::default();
                continue;
            }
            audio.sound(123);
            audio.fade_ticks(60);
            Fade::Black(60).towards(ui, game, return_to, |ui, _| {
                desk.draw(game, c, &hand, ui);
                Ok(())
            })?;
            return Ok(Some(desk.icons));
        }
        if (95..=161).contains(&pad.look[1]) {
            stick_ready = true;
        }
        let menu = b & touch::MENU != 0 || stick_ready && pad.look[1] > 201;
        let spec = b & touch::SPEC != 0 || stick_ready && pad.look[1] < 55;
        if hand.free() && (menu || spec) {
            stick_ready = false;
            if menu {
                hand.cursor = None;
                audio.sound(122);
                if !desk.manage(game, c, &mut hand, pad, ui, audio)? {
                    return Ok(None);
                }
            } else if let Some(index) = hand.item(&c.stock) {
                audio.sound(122);
                c.stock.inspected(crate::campaign::Pick::Borg(index));
                desk.fade(game, c, &hand, ui, true, 30)?;
                if !collection::sheet::inspect(
                    game,
                    &mut c.stock,
                    index,
                    pad,
                    ui,
                    audio,
                    &desk.font,
                    desk.tools.editor,
                )? {
                    return Ok(None);
                }
                desk.fade(game, c, &hand, ui, false, 30)?;
            } else {
                audio.sound(125);
            }
            repeat = Repeat::default();
            continue;
        }
        if hand.free() && b & SELECT != 0 {
            hand.cursor = None;
            audio.sound(119);
            desk.fade(game, c, &hand, ui, true, 30)?;
            if !desk.browse(game, c, &mut hand, lists::Page::Warehouse, pad, ui, audio)? {
                return Ok(None);
            }
            desk.fade(game, c, &hand, ui, false, 30)?;
            repeat = Repeat::default();
            stick_ready = false;
        } else if hand.free() && hand.focus == Focus::Box && b & SQUARE != 0 {
            if let Some(id) = hand.item(&c.stock) {
                hand.cursor = None;
                if !desk.store(game, c, &mut hand, id, pad, ui, audio) {
                    return Ok(None);
                }
            } else {
                audio.sound(125);
            }
        } else if hand.free() && b & START != 0 {
            Fade::Black(30).towards(ui, game, Some(Destination::Keyboard), |ui, _| {
                desk.draw(game, c, &hand, ui);
                Ok(())
            })?;
            if keyboard::edit(
                game,
                &mut c.stock.forces[c.stock.active].name,
                keyboard::Kind::Force,
                pad,
                ui,
                audio,
            )?
            .is_none()
            {
                return Ok(None);
            }
            desk.fade(game, c, &hand, ui, false, 30)?;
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

// No Store or player selection: exercise the actual full board without
// touching a player's collection, even if the test is interrupted.
#[cfg(any(vita_debugger, feature = "preview"))]
pub(super) fn sample_full_box(game: &Game, pad: &mut Pad, ui: &mut Ui) -> Result<()> {
    let mut c = Campaign::editor_sample(game)?;
    blackout(ui);
    let Some(icons) = story::choice::sample_full_box(game, &c.stock, pad, ui)? else {
        return Ok(());
    };
    blackout(ui);
    let start = micros();
    let desk = Desk::load(game, &c.stock, 2000, ui, Some(icons), Default::default())?;
    let mut hand = Hand::default();
    let loaded = micros();
    let mut last = loaded;
    let mut worst = 0;
    let mut frames = 0;
    let mut slowest = 0;
    let mut late = 0;
    for tick in 0..360 {
        pad.read();
        if pad.pressed & (START | QUIT) != 0 {
            break;
        }
        match tick {
            0..=99 => hand.cell = tick * 2,
            100..=219 => {
                hand.focus = Focus::Ring;
                hand.slot = (tick - 100) / 4;
            }
            220..=279 => {
                if tick % 20 == 0 {
                    hand.input(&mut c.stock, R);
                }
            }
            _ => {
                let motion = if tick < 320 { -glam::Vec2::X } else { glam::Vec2::X };
                desk.move_cursor(&mut hand, &c.stock, motion, 255, ui.frames);
            }
        }
        ui.begin();
        desk.draw(game, &c, &hand, ui);
        if tick < 30 {
            ui.veil(Fade::Black(30).colour(tick as u32 + 1, false));
        } else if tick >= 330 {
            ui.veil(Fade::Black(30).colour(tick as u32 - 329, true));
        }
        #[cfg(all(feature = "preview", not(target_os = "vita")))]
        if matches!(tick, 0 | 14 | 29 | 50 | 99 | 160 | 219 | 247 | 315 | 344 | 359) {
            screenshot(ui, &format!("full-editor-{tick}.ppm"))?;
        }
        ui.finish();
        let now = micros();
        if now - last > worst {
            worst = now - last;
            slowest = tick;
        }
        late += usize::from(now - last > 25_000);
        last = now;
        frames += 1;
    }
    checkpoint!(
        "Full editor: 200 pictures, 20 forces, load_us={} frames={frames} elapsed_us={} worst_us={worst} at={slowest} over_25ms={late}",
        loaded - start,
        last - loaded
    );
    drop(desk);
    blackout(ui);
    if frames == 360 {
        story::sample_map(game, pad, ui)?;
        blackout(ui);
    }
    Ok(())
}

#[cfg(all(feature = "preview", not(target_os = "vita")))]
pub(super) fn capture_motion(game: &Game, ui: &mut Ui) -> Result<()> {
    // Hold the camera and cursor still so image differences come from
    // the light, glove and slot materials rather than controller motion.
    let c = Campaign::new(game, 4)?;
    let desk = Desk::load(game, &c.stock, 2000, ui, None, Default::default())?;
    let mut hand = Hand {
        cell: 1,
        ..Hand::default()
    };
    for (name, ticks) in [("hover", BOX_TICKS), ("carry", SLOT_TICKS)] {
        if name == "carry" {
            ensure!(hand.take(&c.stock, 1), "Missing carry sample");
        }
        for tick in 0..=ticks {
            ui.begin();
            desk.draw(game, &c, &hand, ui);
            screenshot(ui, &format!("garage-{name}-{tick:03}.ppm"))?;
            ui.finish();
        }
    }
    Ok(())
}

#[cfg(all(feature = "preview", not(target_os = "vita")))]
pub(super) fn capture(game: &Game, ui: &mut Ui, audio: &mut Audio<'_>) -> Result<()> {
    let mut c = Campaign::new(game, 4)?;
    let desk = Desk::load(game, &c.stock, c.energy, ui, None, Default::default())?;
    let mut hand = Hand::default();
    c.stock.units[1].level = 2;
    c.stock.units[1].experience = 37;
    desk.exercise_cursor(game, ui, &mut c.clone())?;
    // Exercise the same projection and press / move / release path as a
    // finger on the panel. Edits stay local to this capture.
    {
        let mut trial = c.clone();
        let mut cursor = Hand::default();
        ui.begin();
        desk.draw(game, &trial, &cursor, ui);
        screenshot(ui, "garage-board.ppm")?;
        ui.finish();
        for (x, y, button) in [
            (80., 45., L),
            (340., 45., R),
            (795., 44., START),
            (70., 517., SELECT),
            (325., 517., CIRCLE),
            (412., 517., TRIANGLE),
            (510., 517., touch::MENU),
            (601., 517., CROSS),
            (695., 517., touch::SPEC),
            (810., 517., SQUARE),
        ] {
            let _ = desk.point(&mut cursor, &mut trial.stock, Some(glam::Vec2::new(x, y)));
            ensure!(
                matches!(desk.point(&mut cursor, &mut trial.stock, None),
                touch::Action::Button(key) if key == button),
                "Touch button at {x}, {y}"
            );
        }
        for (from, to, order, name) in [
            ([202., 156.], [744., 341.], &[0, 1][..], "touch-insert"),
            ([267., 156.], [723., 274.], &[0, 1, 2][..], "touch-append"),
            ([744., 341.], [795., 402.], &[1, 0, 2][..], "touch-reorder"),
            ([723., 274.], [450., 265.], &[1, 0][..], "garage-drag"),
        ] {
            ui.begin();
            desk.draw(game, &trial, &cursor, ui);
            ui.finish();
            let before = trial.stock.slots().to_vec();
            for point in [from, to] {
                let _ = desk.point(&mut cursor, &mut trial.stock, Some(point.into()));
                let hit = desk.hit(point.into()).context("Missing touch target")?;
                ensure!(cursor.highlight(hit), "Touch highlight missed {hit:?}");
            }
            ensure!(
                desk.preview_slots(&cursor, &trial.stock).as_ref() == order,
                "Projected order"
            );
            ui.begin();
            desk.draw(game, &trial, &cursor, ui);
            screenshot(ui, &format!("{name}.ppm"))?;
            ui.finish();
            ensure!(
                trial.stock.slots() == before,
                "Drag changed the force before release"
            );
            let _ = desk.point(&mut cursor, &mut trial.stock, None);
            ensure!(
                trial.stock.slots() == order,
                "Touch {from:?} to {to:?}: {:?}, wanted {order:?}",
                trial.stock.slots()
            );
        }
        checkpoint!("Force Edit: projected touch pickup, order and return passed");
        let mut wheel = trial.stock.forces[0].clone();
        wheel.name = "Test 20".into();
        trial.stock.forces[19] = wheel;
        trial.stock.active = 19;
        cursor.focus = Focus::Ring;
        cursor.slot = 1;
        for tick in 0..=20 {
            ui.begin();
            desk.draw(game, &trial, &cursor, ui);
            if matches!(tick, 0 | 3 | 6 | 8 | 11 | 20) {
                screenshot(ui, &format!("garage-turn-{tick}.ppm"))?;
            }
            ui.finish();
        }
    }
    for (name, popup) in [
        ("force", manage::Popup::force(game, &c.stock, Some(0))),
        ("confirm", manage::Popup::discard(false, 0)),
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
    {
        let mut trial = c.stock.clone();
        let before = trial.stored.len();
        let mut pad = Pad {
            script: Some([0, DOWN, 0, R, 0, CROSS, 0, CIRCLE].into()),
            ..Default::default()
        };
        ensure!(
            desk.picker(game, &mut trial, &mut pad, ui, audio)? && trial.stored.len() == before + 1,
            "Warehouse picker"
        );
        let earned = trial.units[0].level;
        let mut pad = Pad {
            script: Some(
                [
                    0, SELECT, 0, RIGHT, 0, CIRCLE, 0, SELECT, 0, RIGHT, 0, CROSS, 0, CIRCLE,
                ]
                .into(),
            ),
            ..Default::default()
        };
        ensure!(
            collection::sheet::inspect(game, &mut trial, 0, &mut pad, ui, audio, &desk.font, true)?,
            "Local editor"
        );
        ensure!(
            trial.units[0].level == earned && trial.units[0].story_level == Some(earned + 1),
            "Story level isolation"
        );
    }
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
    let first = collection::translation(game, "name_letters", 0)?
        .chars()
        .next()
        .context("First key")?;
    ensure!(
        c.stock.forces[1].name == first.to_string().repeat(2),
        "Rename copy"
    );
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
    let desk = Desk::load(game, &c.stock, c.energy, ui, None, Default::default())?;
    let mut h = Hand::default();
    for b in [
        RIGHT, CROSS, CROSS, TRIANGLE, RIGHT, CROSS, CROSS, DOWN, DOWN, CROSS, UP, CROSS,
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
