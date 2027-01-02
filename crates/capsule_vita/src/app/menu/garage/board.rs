//! The main garage uses separate depth layers for the grid, miniatures,
//! wheel and hand, then a camera facing the labels and cost panels.
use super::*;
use crate::render::letters::Letters;
use glam::Vec2;
use std::cell::{Cell, RefCell};
use touch::Hit;

const ANGLE: f32 = std::f32::consts::TAU / 65536.;
const EDGE: f32 = 1. - (4. / 3.) / ASPECT;
const HUB: Vec3 = Vec3::new(560., 0., -255.);

#[derive(Clone, Copy, Default)]
pub(super) struct Pose {
    pub tick: usize,
    light_tick: usize,
    active: Option<usize>,
    previous: Option<usize>,
    first: usize,
    before: usize,
    moved: usize,
    switched: usize,
    turn: f32,
}
impl Pose {
    fn step(self) -> f32 {
        ((self.tick - self.moved) as f32 / 8.).min(1.)
    }
    fn rotation(self) -> f32 {
        self.turn * (1. - ((self.tick - self.switched) as f32 / 16.).min(1.))
    }
    fn outgoing(self) -> Option<(usize, f32)> {
        let elapsed = self.tick - self.switched;
        (elapsed <= 11).then_some((self.previous?, self.rotation() - self.turn))
    }
    fn energy_shift(self) -> f32 {
        if self.previous.is_none() {
            return 0.;
        }
        (200. - 20. * (self.tick - self.switched) as f32).max(0.)
    }
    pub(super) fn light(self) -> usize {
        self.light_tick % BOX_TICKS
    }
    fn pulse(self) -> usize {
        let phase = (self.light_tick + PULSE_TICKS / 4) % PULSE_TICKS;
        phase.min(PULSE_TICKS - phase)
    }
}

#[derive(serde::Deserialize)]
struct Hint {
    page: i32,
    pieces: [i32; 4],
    place: [f32; 3],
}

pub(super) struct Board {
    steps: [Vec2; 30],
    offsets: [Vec3; 30],
    links: [Vec2; 12],
    hints: Vec<Hint>,
    pose: Cell<Pose>,
    force_name: RefCell<Option<(String, Letters)>>,
    #[cfg(vita_debugger)]
    draws: Cell<DrawTimes>,
}

// Keep file I/O out of the editor's draw loop.
#[cfg(vita_debugger)]
#[derive(Default, Clone, Copy)]
struct DrawTimes {
    count: u64,
    total: [u64; 3],
    worst: [u64; 3],
    over: u64,
}

#[cfg(vita_debugger)]
impl Drop for Board {
    fn drop(&mut self) {
        let DrawTimes {
            count,
            total,
            worst,
            over,
        } = self.draws.get();
        if count != 0 {
            checkpoint!(
                "Force Edit: {count} draws, {over} over budget, us [grid, wheel, hand and panels] avg={:?} worst frame={worst:?}",
                total.map(|v| v / count)
            );
        }
    }
}

fn offset(step: Vec2) -> Vec3 {
    Vec3::new(-386. + step.x - 106. * step.y.cos(), 7.5, 106. * step.y.sin())
}

impl Board {
    #[cfg(vita_debugger)]
    pub(super) fn sample(&self, phases: [u64; 3]) {
        let mut times = self.draws.get();
        times.count += 1;
        let elapsed = phases.iter().sum::<u64>();
        times.over += u64::from(elapsed > 16_666);
        if elapsed > times.worst.iter().sum::<u64>() {
            times.worst = phases;
        }
        for (total, part) in times.total.iter_mut().zip(phases) {
            *total += part;
        }
        self.draws.set(times);
    }
    pub(super) fn load(game: &Game) -> Result<Self> {
        let mut steps = [Vec2::ZERO; 30];
        for (i, step) in steps.iter_mut().enumerate() {
            let radius = game
                .field("garage_ring_radii", i, "radius")?
                .as_float()
                .context("Ring radius")?;
            let angle = game
                .field("garage_ring_angles", i, "angle")?
                .as_integer()
                .context("Ring angle")?;
            *step = Vec2::new(radius as f32, angle as f32 * ANGLE);
        }
        let mut links = [Vec2::ZERO; 12];
        for (i, link) in links.iter_mut().enumerate() {
            let read = |key| {
                game.field("garage_ring_links", i, key)?
                    .as_integer()
                    .context("Ring link")
            };
            *link = Vec2::new(read("angle")? as f32 * ANGLE, read("shape")? as f32);
        }
        let hints = game
            .table("garage_hints")?
            .rows
            .iter()
            .map(|r| r.clone().try_into())
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(Self {
            steps,
            offsets: steps.map(offset),
            links,
            hints,
            pose: Cell::default(),
            force_name: RefCell::default(),
            #[cfg(vita_debugger)]
            draws: Cell::default(),
        })
    }
    pub(super) fn advance(&self, force: usize, slot: usize, frame: u64) -> Pose {
        let mut p = self.pose.get();
        if p.active.is_none() || p.tick != frame as usize {
            p.light_tick = p.light_tick.wrapping_add(1);
        }
        p.tick = frame as usize;
        let first = slot.saturating_sub(2);
        if p.active != Some(force) {
            if let Some(previous) = p.active {
                let side = if (force + 20 - previous) % 20 <= 10 {
                    -1.
                } else {
                    1.
                };
                p.turn = side * std::f32::consts::FRAC_PI_2;
                p.switched = p.tick;
            }
            p.previous = p.active;
            p.active = Some(force);
            p.before = first;
            p.first = first;
        } else if p.first != first {
            p.before = if p.first.abs_diff(first) == 1 {
                p.first
            } else {
                first
            };
            p.first = first;
            p.moved = p.tick;
        } else if p.step() == 1. {
            p.before = first;
        }
        self.pose.set(p);
        p
    }
    fn limit(&self, pose: Pose, slot: usize) -> Vec2 {
        // The cutoff follows the track half a slot behind the icon, even
        // when the two straddle the end of the table.
        let first = pose.before as f32 + (pose.first as f32 - pose.before as f32) * pose.step();
        let index = (slot as f32 - first - 0.5).rem_euclid(30.);
        let row = index as usize % 30;
        self.steps[row].lerp(self.steps[(row + 1) % 30], index.fract())
    }
}

fn project(camera: Mat4, point: Vec3) -> Vec2 {
    let clip = camera.project_point3(point);
    Vec2::new(480. * (1. + clip.x), 272. * (1. - clip.y))
}

fn size(scale: f32) -> Affine3A {
    Affine3A::from_scale(Vec3::splat(scale))
}

// The controller moves the point below the hand. A finger already marks
// the drop point on the screen, so put the glove root on that ray at y=0.
fn hand_anchor(camera: Mat4, target: Vec3, touch: bool, carrying: bool) -> Vec3 {
    let board = target.with_y(0.);
    if touch {
        return board;
    }
    // Lifting toward the eye also moves the image sideways, especially
    // over the right-anchored wheel on a wide screen. Preserve the drop
    // column in projection while retaining the retail vertical offset.
    let mut hand = board.with_y(if carrying { 80. } else { 50. });
    let depth = |p: Vec3| camera.row(3).dot(p.extend(1.));
    hand.x *= depth(hand) / depth(board);
    hand
}

fn grip(hand: Vec3) -> Affine3A {
    // Same camera-facing grip for both inputs. The offset is in the
    // miniature's own coordinates, before scaling it to three quarters.
    let facing = Affine3A::from_rotation_x((FOCUS.y - EYE.y).atan2(EYE.z - FOCUS.z));
    place(hand) * facing * size(0.75) * place(Vec3::new(0., -50., 0.))
}

fn shifted(camera: Mat4, by: f32) -> Mat4 {
    Mat4::from_translation(Vec3::X * by) * camera
}

impl Ui {
    pub(in crate::app::menu) fn pad_symbol(&mut self, x: f32, y: f32, key: u32, ink: [u8; 4]) {
        let centre = Vec2::new(x, y);
        let mut stroke = |a: Vec2, b: Vec2| self.line(centre + a, centre + b, 2.5, ink);
        match key {
            CROSS => {
                stroke(Vec2::splat(-6.), Vec2::splat(6.));
                stroke(Vec2::new(-6., 6.), Vec2::new(6., -6.));
            }
            TRIANGLE => {
                let [a, b, c] = [Vec2::new(0., -8.), Vec2::new(-8., 6.), Vec2::new(8., 6.)];
                stroke(a, b);
                stroke(b, c);
                stroke(c, a);
            }
            SQUARE => {
                let [a, b, c, d] = [
                    Vec2::splat(-7.),
                    Vec2::new(7., -7.),
                    Vec2::splat(7.),
                    Vec2::new(-7., 7.),
                ];
                stroke(a, b);
                stroke(b, c);
                stroke(c, d);
                stroke(d, a);
            }
            CIRCLE => {
                let mut previous = Vec2::X * 8.;
                for step in 1..=16 {
                    let next = Vec2::from_angle(std::f32::consts::TAU * step as f32 / 16.) * 8.;
                    stroke(previous, next);
                    previous = next;
                }
            }
            _ => (),
        }
    }
}

impl Desk {
    pub(super) fn tag(&self, number: usize, p: Vec3, camera: Mat4, ring: bool) {
        let (plate, digit, base, start, step) = if ring {
            (8, 9, place(p) * Affine3A::from_rotation_x(-1.008), -3.5, 7.)
        } else {
            (149, 150, place(p), -4.5, 9.)
        };
        self.deck.draw(plate, 0, base, camera, false);
        let x = if number < 10 { 0. } else { start };
        for i in 0..if number < 10 { 1 } else { 2 } {
            let n = if i == 0 && number >= 10 {
                number / 10
            } else {
                number % 10
            };
            let offset = Vec3::new(x + step * i as f32, 0., 0.1);
            self.deck.draw(digit, n, base * place(offset), camera, false);
        }
    }

    pub(super) fn wheel(
        &self,
        game: &Game,
        stock: &Stock,
        h: &Hand,
        slots: &[usize],
        pose: Pose,
        desk: Mat4,
    ) -> Option<Vec3> {
        if let Some((old, angle)) = pose.outgoing() {
            let leaving = Pose {
                before: 0,
                first: 0,
                ..pose
            };
            self.ring(
                game,
                stock,
                None,
                &stock.forces[old].slots,
                leaving,
                desk,
                old,
                angle,
            );
        }
        self.ring(
            game,
            stock,
            Some(h),
            slots,
            pose,
            desk,
            stock.active,
            pose.rotation(),
        )
    }

    fn ring(
        &self,
        game: &Game,
        stock: &Stock,
        hand: Option<&Hand>,
        slots: &[usize],
        pose: Pose,
        desk: Mat4,
        index: usize,
        angle: f32,
    ) -> Option<Vec3> {
        let camera = shifted(desk, EDGE);
        let hub = place(HUB) * Affine3A::from_rotation_y(angle);
        let board = &self.board;
        let paid = stock.paid_count(slots, self.limit);
        self.deck.draw(6, 0, hub, camera, true);
        if let Some(id) = self.ring_light {
            self.deck.draw(id, pose.light(), hub, camera, true);
        }
        let force = index + 1;
        for i in 0..if force >= 10 { 2 } else { 1 } {
            let digit = if force >= 10 && i == 0 {
                force / 10
            } else {
                force % 10
            };
            let x = if force < 10 {
                -511.9
            } else {
                -518.4 + 13. * i as f32
            };
            self.deck
                .draw(10, digit, hub * place(Vec3::new(x, 4.81, -181.62)), camera, false);
        }
        let name = &stock.forces[index].name;
        if !name.is_empty() && angle.abs() < 0.01 {
            let mut label = board.force_name.borrow_mut();
            if label.as_ref().is_none_or(|(old, _)| old != name) {
                *label = Some((
                    name.clone(),
                    collection::letters(game, &self.font, name, FORCE_NAME_INK),
                ));
            }
            let top = project(camera, HUB + Vec3::new(-481.54, 3.01, -181.6)) - Vec2::Y * 15.;
            let fit = (10. / name.chars().count().max(1) as f32).min(1.);
            label
                .as_ref()
                .unwrap()
                .1
                .draw(usize::MAX, top.into(), 1.28 * fit, 22.5 * fit);
        }
        // The illuminated band has eleven visible segments. Its movement
        // uses the next row of the link table, including the final sentinel.
        for i in 0..11 {
            let backwards = pose.first < pose.before;
            let first = pose.first.max(pose.before);
            if (first + i + 27) % 30 >= paid {
                continue;
            }
            let share = if backwards {
                pose.step()
            } else if pose.first != pose.before {
                1. - pose.step()
            } else {
                0.
            };
            let link = board.links[i].lerp(board.links[i + 1], share);
            let transform = hub * place(Vec3::new(-386., 0.1, 0.)) * Affine3A::from_rotation_y(link.x);
            self.deck.draw(
                171,
                link.y.round() as usize * PULSE_LOOKS + pose.pulse(),
                transform,
                camera,
                true,
            );
        }
        let mut points = [None; 30];
        let mut targets = self.targets.borrow_mut();
        let mut cursor = None;
        for (i, visible) in points.iter_mut().enumerate() {
            let now = (30 + i - pose.first) % 30;
            let offset = if pose.first == pose.before {
                board.offsets[now]
            } else {
                let before = (30 + i - pose.before) % 30;
                offset(board.steps[before].lerp(board.steps[now], pose.step()))
            };
            let p = hub.transform_point3(offset);
            if i == 0 || i == paid {
                let limit = board.limit(pose, i);
                let marker =
                    hub * place(Vec3::new(-386. + limit.x, 0.2, 0.)) * Affine3A::from_rotation_y(limit.y);
                self.deck.draw(162, 0, marker, camera, true);
            }
            let xy = project(camera, p);
            if !(-50. ..=1010.).contains(&xy.x) || !(-50. ..=594.).contains(&xy.y) {
                continue;
            }
            *visible = Some(p);
            let selected = hand.is_some_and(|h| h.highlight(Hit::Ring(i)));
            self.deck
                .draw(7, if selected { 10 } else { 0 }, place(p), camera, true);
            if selected {
                self.deck.draw(
                    125,
                    pose.light_tick % SLOT_TICKS,
                    place(p + Vec3::new(0., 0.3, -10.)),
                    camera,
                    false,
                );
                if hand.is_some_and(|h| h.point().is_none()) {
                    cursor = Some(touch::on_board(desk, xy));
                }
            }
            if hand.is_some() && angle == 0. {
                targets.push((xy - Vec2::Y * 10., Hit::Ring(i)));
            }
        }
        let carried = hand.and_then(|h| h.drag()).and_then(|f| f.carried(stock));
        for (i, point) in points.into_iter().enumerate().rev() {
            let Some(p) = point else { continue };
            if let Some(&id) = slots.get(i)
                && carried != Some(id)
                && !hand.is_some_and(|h| h.cursor.is_none() && !h.free() && h.slot == i)
                && let Some(icon) = stock.units[id].icon
            {
                self.icons.draw(
                    icon,
                    0,
                    place(p) * Affine3A::from_rotation_x(-1.008) * size(0.5),
                    camera,
                    false,
                );
            }
            self.tag(i + 1, p + Vec3::new(-11.8, 0.48, 12.5), camera, true);
        }
        cursor
    }

    pub(super) fn draw_hand(&self, stock: &Stock, h: &Hand, pose: Pose, camera: Mat4, target: Option<Vec3>) {
        let held = h.carrying(stock);
        let Some(p) = target.filter(|p| p.is_finite()) else {
            return;
        };
        let hand = hand_anchor(camera, p, h.finger.is_some(), held.is_some());
        // The miniature is a depth-free sprite. Draw it first so it
        // cannot cover the fingers, even while dragging between panels.
        if let Some(icon) = held.and_then(|id| stock.units[id].icon) {
            self.icons.draw(icon, 0, grip(hand), camera, false);
        }
        self.deck.draw(
            if held.is_some() { 5 } else { 4 },
            pose.pulse(),
            place(hand),
            camera,
            true,
        );
    }

    fn digits(&self, piece: usize, mut value: u32, first: Vec3, scale: f32, camera: Mat4) {
        for n in 0..6 {
            let p = first - Vec3::X * (5.5 * n as f32);
            self.deck.draw(
                piece,
                (value % 10) as usize,
                place(p) * size(scale),
                camera,
                false,
            );
            value /= 10;
            if value == 0 {
                break;
            }
        }
    }

    fn energy(&self, front: Mat4, cost: u32, shift_x: f32) {
        if shift_x >= 200. {
            return;
        }
        let energy = shifted(front, EDGE);
        for (i, (origin, label, shift, start, value)) in [
            ([113., 15., -425.], 129, [-19., 14., 0.], 25., cost),
            ([110., -4., -425.], 128, [23.26, 0., 0.1], 30.5, self.limit),
            (
                [114.3, -16.8, -425.],
                173,
                [-18., 0., 0.1],
                26.2,
                self.limit.abs_diff(cost),
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let p = Vec3::from(origin) + Vec3::X * shift_x;
            let over = usize::from(cost > self.limit && i != 1);
            self.deck.draw([130, 132, 131][i], over, place(p), energy, false);
            self.deck.draw(
                label,
                if i == 2 { over } else { 0 },
                place(p + Vec3::from(shift)),
                energy,
                false,
            );
            self.digits(126, value.min(999999), p + Vec3::new(start, 0., 0.1), 1., energy);
        }
    }

    pub(super) fn panels(
        &self,
        game: &Game,
        s: &Stock,
        h: &Hand,
        pose: Pose,
        cursor: Option<Vec3>,
        cost: u32,
        ui: &mut Ui,
    ) {
        let front = opengl::perspective(30f32.to_radians(), ASPECT, 1., 1200.);
        if let Some((old, _)) = pose.outgoing() {
            let old_cost = s.forces[old].slots.iter().map(|&id| s.units[id].cost).sum();
            self.energy(front, old_cost, 200. - pose.energy_shift());
        }
        self.energy(front, cost, pose.energy_shift());
        let held = h.carrying(s);
        let item = held.or_else(|| h.item(s).filter(|id| h.over_ring() || !s.slots().contains(id)));
        if let Some(id) = item
            && let Some(p) = cursor
        {
            let unit = &s.units[id];
            let name = &game.index.entries[&unit.borg].name;
            let base = Vec3::new(
                if p.x > 0. { -100. } else { -8. },
                if p.z < -220. { -70. } else { 55. },
                -415.,
            );
            self.deck.draw(33, 0, place(base), front, false);
            if let Some(i) = ["alternate", "gold", "silver", "crystal", "black"]
                .iter()
                .position(|&v| v == unit.colour)
            {
                self.deck
                    .draw(137 + i, 0, place(base + Vec3::new(66.5, 16.7, 0.7)), front, false);
            }
            // Moving back over a row should not allocate, colour and
            // upload its name textures again. Keep the last two rows.
            let mut names = self.names.borrow_mut();
            if names.last().is_none_or(|(old, _)| old != name) {
                if let Some(i) = names.iter().position(|(old, _)| old == name) {
                    names[i..].rotate_left(1);
                } else {
                    if names.len() == 10 {
                        names.remove(0);
                    }
                    names.push((name.clone(), collection::letters(game, &self.font, name, 34)));
                }
            }
            let top = project(front, base + Vec3::new(-30., 16.8, 0.7)) - Vec2::Y * 13.;
            let fit = (11. / name.chars().count().max(1) as f32).min(1.);
            names
                .last()
                .unwrap()
                .1
                .draw(usize::MAX, top.into(), 1.06 * fit, 20.8 * fit);
            self.digits(34, unit.cost, base + Vec3::new(57.5, 3.34, 0.3), 1.2, front);
            self.digits(
                34,
                unit.level as u32 + 1,
                base + Vec3::new(57.5, -5.34, 0.3),
                1.2,
                front,
            );
        }
        let top = shifted(front, -EDGE);
        for (id, x, y, z) in [
            (154, -49.6, 74.2, -336.),
            (155, -42.5, 74.2, -334.6),
            (158, -85.25, 73.5, -332.4),
            (159, -14.5, 73.5, -332.4),
        ] {
            self.deck.draw(id, 0, place(Vec3::new(x, y, z)), top, false);
        }
        if pose.tick % 72 < 49 {
            for (x, angle) in [(-93.75, 0.), (-5.45, std::f32::consts::PI)] {
                self.deck.draw(
                    160,
                    0,
                    place(Vec3::new(x, 74.2, -334.6)) * Affine3A::from_rotation_z(angle),
                    top,
                    false,
                );
            }
        }
        let wide = Affine3A::from_scale(Vec3::new(ASPECT * 0.75, 1., 1.));
        self.deck
            .draw(3, 0, wide * place(Vec3::new(-18., -67.5, -272.)), front, false);
        // Retain the disc's labels and button backs but replace the
        // GameCube keycaps with the local bindings.
        for (index, hint) in self.board.hints.iter().filter(|v| v.page == 3).enumerate() {
            for part in [3, 2] {
                let mut id = hint.pieces[part];
                if id < 0 {
                    continue;
                }
                if index == 4 && part == 2 && held.is_some() {
                    id += 1;
                }
                let offset = [
                    Vec3::ZERO,
                    Vec3::new(0., 2.8, 0.1),
                    Vec3::new(5., 0., 0.1),
                    Vec3::new(0., 0., -0.1),
                ][part];
                self.deck.draw(
                    id as usize,
                    0,
                    place(Vec3::from(hint.place) + offset),
                    front,
                    false,
                );
            }
            let at = project(front, Vec3::from(hint.place));
            let ink = if pose.tick & 16 != 0 { GOLD } else { WHITE };
            match index {
                0 => ui.centred(at.x, at.y - 10., 17., "L/R", ink),
                1 | 2 | 4 => ui.pad_symbol(at.x, at.y, [0, CIRCLE, TRIANGLE, 0, CROSS][index], ink),
                3 | 5 => {
                    ui.centred(at.x - 3., at.y - 10., 18., "R", ink);
                    let dir = if index == 3 { 1. } else { -1. };
                    for n in 0..5 {
                        ui.rect(
                            [
                                at.x + 2. + n as f32,
                                at.y + (n as f32 - 2.) * dir,
                                9. - 2. * n as f32,
                                2.,
                            ],
                            ink,
                        );
                    }
                }
                _ => (),
            }
        }
        ui.centred(72., 505., 21., "Select  Storage", DARK);
        if held.is_none() {
            ui.pad_symbol(810., 517., SQUARE, DARK);
            ui.centred(
                873.,
                505.,
                21.,
                if h.over_ring() { "Remove" } else { "Store" },
                DARK,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn touch_tracks_the_drop_point_and_only_the_controller_lifts_the_grip() {
        let camera = desk_camera();
        for xy in [[202., 156.], [450., 265.], [744., 341.], [795., 402.]] {
            let point = Vec2::from(xy);
            let target = touch::on_board(camera, point);
            for carrying in [false, true] {
                let finger = hand_anchor(camera, target, true, carrying);
                assert!(project(camera, finger).distance(point) < 0.05);
                let controller = hand_anchor(camera, target, false, carrying);
                assert_eq!(controller.y, if carrying { 80. } else { 50. });
                assert!((project(camera, controller).x - point.x).abs() < 0.05);
                assert!(project(camera, controller).y < point.y);
                for anchor in [finger, controller] {
                    let art = grip(anchor);
                    let top = art.transform_point3(Vec3::Y * 50.);
                    assert!(top.distance(anchor) < 0.001);
                    let foot = project(camera, art.translation.into());
                    let root = project(camera, anchor);
                    assert!((foot.x - root.x).abs() < 0.01 && foot.y > root.y);
                }
            }
        }
    }

    #[test]
    fn lights_follow_the_disc_tracks_each_tick() {
        // Five complete 80-tick glows, four 100-tick sweeps and the
        // full range of hand colours, including both turning points.
        for light_tick in 0..=400 {
            let pose = Pose {
                light_tick,
                ..Default::default()
            };
            let phase = (light_tick as f32 * 11.25).to_radians();
            assert!((pulse_look(pose.pulse()) - (0.5 + phase.sin() * 0.5)).abs() < 0.00001);
            assert_eq!(pose.light(), light_tick % 100);
            assert_eq!(
                (pose.light_tick % SLOT_TICKS) as f32 * 1.25,
                light_tick as f32 * 1.25 % 100.
            );
        }
    }

    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn force_names_use_the_disc_white_and_blue_pair() -> Result<()> {
        let disc = std::env::var_os("CAPSULE_DISC").context("disc")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("cache")?;
        let (lib, _) = crate::cache::load(crate::paths(disc.into(), "../../content"), Path::new(&cache))?;
        let palette = lib.palettes.values().next().context("Message colours")?;
        let ink = palette.colours[FORCE_NAME_INK];
        let byte = |c: f32| (c * 255.).round() as u8;
        assert_eq!(ink.inside.map(byte), [224; 3]);
        assert_eq!(ink.outline.map(byte), [0, 80, 224]);
        Ok(())
    }

    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn every_highlight_tick_reaches_the_baked_vertices() -> Result<()> {
        let disc = std::env::var_os("CAPSULE_DISC").context("disc")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("cache")?;
        let game = Game::load(crate::paths(disc.into(), "../../content"), Path::new(&cache))?;
        let file = screen::menu_scene(&game.library, Destination::Editor.name(), 173, Desk::frames)?;
        let (deck, shine) = Desk::prepare_deck(file);
        assert_eq!(deck.distinct_looks(1), 100);
        assert_eq!(deck.distinct_looks(124), 100);
        assert_eq!(deck.distinct_looks(125), 80);
        assert_eq!(deck.distinct_looks(6), 1);
        assert_eq!(deck.distinct_looks(shine.context("Wheel shine")?), 100);
        for glove in [4, 5] {
            assert_eq!(deck.distinct_looks(glove), PULSE_LOOKS, "glove {glove}");
        }
        Ok(())
    }

    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn wheel_uses_the_disc_tracks_and_turns_through_the_shorter_side() -> Result<()> {
        let disc = std::env::var_os("CAPSULE_DISC").context("disc")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("cache")?;
        let game = Game::load(crate::paths(disc.into(), "../../content"), Path::new(&cache))?;
        let board = Board::load(&game)?;
        assert_eq!(board.hints.iter().filter(|h| h.page == 3).count(), 6);
        assert_eq!(board.steps[2], Vec2::ZERO);
        assert_eq!(board.links[11].y, 20.);
        assert_eq!(board.advance(0, 0, 100).rotation(), 0.);
        let pose = board.advance(0, 3, 102);
        assert_eq!((pose.first, pose.before, pose.step()), (1, 0, 0.));
        let halfway = board.advance(0, 3, 106);
        assert_eq!(halfway.step(), 0.5);
        assert_eq!(board.limit(halfway, 0), board.steps[29]);
        assert_eq!(board.limit(halfway, 3), board.steps[2]);
        assert_eq!(board.advance(0, 3, 110).step(), 1.);
        let start = board.advance(19, 0, 111);
        assert_eq!(start.rotation(), std::f32::consts::FRAC_PI_2);
        assert_eq!(start.outgoing(), Some((0, 0.)));
        assert_eq!(start.energy_shift(), 200.);
        let mid = board.advance(19, 0, 119);
        assert_eq!(mid.outgoing(), Some((0, -mid.rotation())));
        assert_eq!(mid.energy_shift(), 40.);
        assert!(board.advance(19, 0, 123).outgoing().is_none());
        assert_eq!(board.advance(19, 0, 127).rotation(), 0.);
        assert_eq!(board.advance(0, 0, 128).rotation(), -std::f32::consts::FRAC_PI_2);
        let camera = opengl::perspective(30f32.to_radians(), ASPECT, 20., 2500.)
            * view::look_at_mat4(Vec3::new(0., 475., 32.), Vec3::new(0., -480., -570.), Vec3::Y);
        for pt in [
            Vec2::new(140., 140.),
            Vec2::new(480., 272.),
            Vec2::new(795., 402.),
        ] {
            assert!(project(camera, touch::on_board(camera, pt)).distance(pt) < 0.01);
        }
        Ok(())
    }
}
