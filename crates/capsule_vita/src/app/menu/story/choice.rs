//! Story's force choice, between the mission board and the VS screen.
//! Browsing is read-only until the player accepts or opens the garage.
use super::*;
use crate::campaign::Stock;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Next {
    Back,
    Fight,
    Quit,
}

struct Selection {
    forces: Vec<usize>,
    cursor: usize,
}
impl Selection {
    fn new(stock: &Stock) -> Self {
        let forces: Vec<_> = stock
            .forces
            .iter()
            .enumerate()
            .filter_map(|(i, f)| (!f.slots.is_empty()).then_some(i))
            .collect();
        let cursor = forces.iter().position(|&n| n == stock.active).unwrap_or(0);
        Self { forces, cursor }
    }
    fn current(&self) -> Option<usize> {
        self.forces.get(self.cursor).copied()
    }
    fn move_by(&mut self, b: u32) -> bool {
        let step = i32::from(b & (RIGHT | R) != 0) - i32::from(b & (LEFT | L) != 0);
        if self.forces.len() < 2 || step == 0 {
            return false;
        }
        self.cursor = wrap(self.cursor, step, self.forces.len());
        true
    }
}

pub(super) fn choose(
    game: &Game,
    pad: &mut Pad,
    ui: &mut Ui,
    audio: &mut Audio<'_>,
    s: &mut Campaign,
    store: &mut Store,
    limit: u32,
) -> Result<Next> {
    loop {
        let mut selection = Selection::new(&s.stock);
        let panel = Panel::load(game, &s.stock)?;
        audio.music(&game.library, 24, 1.);
        let mut repeat = Repeat::default();
        let mut frame = 0u32;
        let mut chosen = None;
        loop {
            pad.read();
            let b = pad.pressed | repeat.read(pad);
            if b & QUIT != 0 {
                return Ok(Next::Quit);
            }
            frame = frame.saturating_add(1);
            if let Some(start) = chosen {
                if frame - start == 32 {
                    audio.fade();
                }
                if frame - start >= 92 {
                    return Ok(Next::Fight);
                }
            } else if frame > 64 {
                if selection.move_by(b) {
                    audio.sound(119);
                }
                if b & CIRCLE != 0 {
                    audio.sound(123);
                    return Ok(Next::Back);
                }
                if b & TRIANGLE != 0 {
                    if let Some(i) = selection.current() {
                        s.stock.active = i;
                    }
                    audio.sound(122);
                    break;
                }
                if b & (CROSS | START) != 0 {
                    if let Some(i) = selection
                        .current()
                        .filter(|&n| !s.stock.paid_at(n, limit).is_empty())
                    {
                        s.stock.active = i;
                        chosen = Some(frame);
                        audio.sound(122);
                    } else {
                        audio.sound(125);
                    }
                }
            } else if b & (CROSS | START) != 0 {
                frame = 64;
            }
            ui.begin();
            panel.draw(ui, &s.stock, &selection, limit, frame, chosen);
            ui.finish();
        }
        // The garage has its own copy of the miniature scene.
        drop(panel);
        if !garage::edit_with_limit(game, pad, ui, audio, s, limit)? {
            return Ok(Next::Quit);
        }
        store.write(game, s)?;
    }
}

#[derive(Deserialize)]
struct Layout {
    line: LineLayout,
    rows: Rows,
}
#[derive(Deserialize)]
struct LineLayout {
    most: usize,
    two_from: usize,
    starts: Vec<[f32; 2]>,
    depths: [f32; 3],
    size: f32,
    growth: f32,
    largest: f32,
}
#[derive(Deserialize)]
struct Rows {
    firsts: Vec<usize>,
    step: f32,
    starts: [f32; 2],
    depth: f32,
    apart: f32,
    darker: f32,
}
struct Spot {
    x: f32,
    z: f32,
    size: f32,
    shade: f32,
}
impl Layout {
    fn load() -> Result<Self> {
        let settings: toml::Table = toml::from_str(include_str!(
            "../../../../../../content/definitions/tables/force_look.toml"
        ))?;
        Ok(settings["borgs"].clone().try_into()?)
    }
    fn spot(&self, count: usize, slot: usize) -> Spot {
        let line = &self.line;
        if count <= line.most {
            let [start, gap] = line.starts[count];
            return Spot {
                x: start + gap * slot as f32,
                z: line.depths[if count < line.two_from { 0 } else { 1 + slot % 2 }],
                size: (line.size + line.growth * (line.most - count) as f32).min(line.largest),
                shade: 1.,
            };
        }
        let rows = &self.rows;
        let row = rows.firsts.partition_point(|&first| first <= slot) - 1;
        Spot {
            x: rows.step * (slot - rows.firsts[row]) as f32 - rows.starts[row % 2],
            z: rows.depth - rows.apart * row as f32,
            size: 1.,
            shade: 1. - rows.darker * row as f32,
        }
    }
}

struct Panel {
    art: Pieces,
    icons: Pieces,
    names: std::collections::BTreeMap<usize, crate::render::letters::Letters>,
    layout: Layout,
}
fn camera() -> Mat4 {
    opengl::perspective(41f32.to_radians(), ASPECT, 1., 3000.)
}
fn size(x: f32, y: f32) -> Affine3A {
    Affine3A::from_scale(Vec3::new(x, y, 1.))
}
impl Panel {
    fn load(game: &Game, stock: &Stock) -> Result<Self> {
        let mut art = Pieces::sampled(
            screen::scene(&game.library, "vsel01_mdl.arc")?,
            |i| match i {
                6 | 7 | 9 | 24 | 38 | 107..=110 | 145 => 1,
                8 | 39 => 10,
                98 => 30,
                _ => 0,
            },
            |id, n| {
                if id == 98 {
                    [(n * 4) as f32, 3., (n * 4) as f32]
                } else {
                    [n as f32; 3]
                }
            },
        );
        art.upload();
        let needed: std::collections::BTreeSet<_> = stock
            .forces
            .iter()
            .flat_map(|f| &f.slots)
            .filter_map(|&i| stock.units[i].icon)
            .collect();
        let icons = Pieces::new(screen::scene(&game.library, "unitall_mdl.arc")?, |i| {
            usize::from(needed.contains(&i))
        });
        let mut names = std::collections::BTreeMap::new();
        if stock.forces.iter().any(|f| !f.name.is_ascii()) {
            let font = collection::text_file(game, "msg00.mdt")?;
            for (i, force) in stock
                .forces
                .iter()
                .enumerate()
                .filter(|(_, f)| !f.name.is_ascii())
            {
                names.insert(i + 1, collection::letters(game, &font, &force.name, 5));
            }
        }
        Ok(Self {
            art,
            icons,
            names,
            layout: Layout::load()?,
        })
    }
    fn disk(&self, stock: &Stock, slots: &[usize], paid: usize) {
        let (id, angle) = match slots.len() {
            0 => (145, 0.),
            1..=15 => (107, 29.99817f32),
            16..=23 => (108, 39.99573),
            _ => (109, 49.99878),
        };
        let lean = angle.to_radians();
        let tilt = Affine3A::from_rotation_x(lean);
        let base = at(0., -7.5026, -554.197) * tilt;
        // The fasteners on the underside must be hidden by the plate.
        self.art.draw(id, 0, base, camera(), true);
        // Back row first. Stands follow the slope but the pictures stand upright.
        for (i, &unit) in slots.iter().enumerate().rev() {
            let Spot { x, z, size: k, shade } = self.layout.spot(slots.len(), i);
            let colour = if i < paid {
                [shade, shade, shade, 1.]
            } else {
                [0., 0., 0., 0.25]
            };
            let stand = base * at(x, 0.5, z) * size(k, k);
            if i < paid {
                self.art.draw(110, 0, stand, camera(), false);
            } else {
                self.art.paint(110, 0, stand, camera(), false, colour);
            }
            if let Some(icon) = stock.units[unit].icon {
                let (sin, cos) = lean.sin_cos();
                let up = k * cos * cos + sin * sin;
                let back = (k - 1.) * cos * sin;
                let foot = base.transform_point3(Vec3::new(x, 0.5 + 0.5 * k, z + 2.4238));
                let pos = Affine3A::from_translation(foot)
                    * Affine3A::from_rotation_x(back.atan2(up))
                    * size(k, up.hypot(back));
                self.icons.paint(icon, 0, pos, camera(), false, colour);
            }
        }
    }
    fn signs(&self, ui: &mut Ui, number: usize, name: &str, cost: u32) {
        let label = at(-71.0409, -126., -480.);
        self.art.draw(9, 0, label, camera(), false);
        self.art
            .draw(38, 0, label * at(14.1467, 28.903, 1.), camera(), false);
        for (index, n) in number.to_string().bytes().enumerate() {
            self.art.draw(
                39,
                (n - b'0') as usize,
                label * at([37.3914, 51.2744][index], 28.903, 1.),
                camera(),
                false,
            );
        }
        if let Some(label) = self.names.get(&number) {
            let fit = (10. / name.chars().count().max(1) as f32).min(1.);
            label.draw(usize::MAX, [388., 436.], 1.1 * fit, 22. * fit);
        } else {
            ui.text(388., 436., 29., name, WHITE);
        }
        let price = at(-188., -108.633, -479.) * Affine3A::from_rotation_z(13.99658f32.to_radians());
        self.art.draw(7, 0, price, camera(), false);
        let digits = cost.to_string();
        for (i, n) in digits.bytes().enumerate() {
            let x = 17.36 * (i as f32 + 0.5 - 0.5 * digits.len() as f32);
            self.art.draw(
                8,
                (n - b'0') as usize,
                price * at(x, -7.9391, 0.5),
                camera(),
                false,
            );
        }
    }
    fn draw(
        &self,
        ui: &mut Ui,
        stock: &Stock,
        selection: &Selection,
        limit: u32,
        frame: u32,
        chosen: Option<u32>,
    ) {
        self.art.draw(
            98,
            ((frame % 120) / 4) as usize,
            self.art.place(98),
            opengl::perspective(41f32.to_radians(), 4. / 3., 1., 3000.),
            false,
        );
        let wave = (std::f32::consts::TAU * (frame % 64) as f32 / 64.).cos();
        let (x, y) = if frame < 16 { (9., -1.) } else { (0.15, -0.15) };
        self.art.draw(
            24,
            0,
            at(0., 67.4281, -270.) * size(1. + x * wave, 1. + y * wave),
            camera(),
            false,
        );
        let active = selection.current();
        let (number, name, slots) = active.map_or((0, "", &[][..]), |i| {
            let f = &stock.forces[i];
            (i + 1, f.name.as_str(), &f.slots[..])
        });
        let paid = active.map_or(0, |i| stock.paid_at(i, limit).len());
        let cost = slots.iter().map(|&i| stock.units[i].cost).sum();
        self.disk(stock, slots, paid);
        self.signs(ui, number, name, cost);
        if selection.forces.len() > 1
            && frame >= 65
            && chosen.map_or((frame - 65) / 32 % 2 == 0, |t| (frame - t) / 2 % 2 == 0)
        {
            self.art.draw(6, 0, at(0., -13.5934, -330.), camera(), false);
        }
        let status = if active.is_none() {
            "Create a force".into()
        } else if paid == 0 {
            "Over budget".into()
        } else {
            format!("{paid} / {} ready", slots.len())
        };
        ui.rect([715., 397., 210., 82.], DARK);
        ui.centred(820., 404., 28., &format!("Limit   {limit} GF"), WHITE);
        ui.centred(
            820.,
            440.,
            26.,
            &status,
            if paid == 0 { [255, 120, 64, 255] } else { GOLD },
        );
        ui.rect([0., 497., 960., 47.], DARK);
        ui.centred(
            480.,
            505.,
            25.,
            "Left / Right   Force      Triangle   Force Edit      Cross   Fight      Circle   Back",
            WHITE,
        );
        let dark = chosen.map_or(60u32.saturating_sub(frame), |at| {
            (frame - at).saturating_sub(32).min(60)
        });
        if dark != 0 {
            ui.overlay([0, 0, 0, (dark * 255 / 60) as u8]);
        }
    }
}

#[cfg(all(feature = "preview", not(target_os = "vita")))]
pub(super) fn capture(game: &Game, ui: &mut Ui) -> Result<()> {
    let mut stock = Campaign::new(game, 5)?.stock;
    for i in 3..30 {
        stock.units.push(stock.units[i % 3].clone());
        stock.box_ids.push(i);
    }
    stock.forces[0].slots = (0..30).collect();
    stock.forces[19].slots = vec![1];
    let panel = Panel::load(game, &stock)?;
    ui.begin();
    panel.draw(ui, &stock, &Selection::new(&stock), 7000, 90, None);
    screenshot(ui, "force-choice-full.ppm")?;
    ui.finish();
    for count in [30, 16, 9, 8, 3, 1, 0] {
        stock.forces[0].slots.truncate(count);
        if count == 0 {
            stock.forces[19].slots.clear();
        }
        ui.begin();
        panel.draw(ui, &stock, &Selection::new(&stock), 600, 72, None);
        screenshot(ui, &format!("force-choice-{count}.ppm"))?;
        ui.finish();
    }
    Ok(())
}

#[cfg(all(feature = "preview", not(target_os = "vita")))]
pub(super) fn exercise(game: &Game, ui: &mut Ui, audio: &mut Audio<'_>) -> Result<()> {
    let (mut store, _) = Store::open(game)?;
    let mut s = Campaign::new(game, 5)?;
    s.builds_force = true;
    s.stock.forces[19].slots = vec![1, 0];
    let limit = s.stock.units[1].cost;
    let mut pad = Pad {
        script: Some([START, 0, LEFT, 0, CIRCLE].into()),
        ..Default::default()
    };
    ensure!(
        choose(game, &mut pad, ui, audio, &mut s, &mut store, limit)? == Next::Back && s.stock.active == 0,
        "Cancelled force choice"
    );
    // Refuse the over-budget first unit. Skip empty forces, visit the
    // garage, add a borg and commit just the affordable prefix.
    pad.script = Some(
        [
            START, 0, CROSS, 0, RIGHT, 0, TRIANGLE, 0, RIGHT, 0, RIGHT, 0, CROSS, 0, CROSS, 0, CIRCLE, 0,
            START, 0, CROSS,
        ]
        .into_iter()
        .chain([0; 93])
        .collect(),
    );
    ensure!(
        choose(game, &mut pad, ui, audio, &mut s, &mut store, limit)? == Next::Fight
            && s.stock.active == 19
            && s.stock.slots() == [1, 0, 2]
            && s.stock.paid(limit) == [1],
        "Force choice handoff"
    );
    checkpoint!("Force choice: cancelled, refused over budget, edited Force 20 and accepted one borg");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stands_change_rows_without_reusing_positions() -> Result<()> {
        let layout = Layout::load()?;
        for count in 1..=30 {
            let mut previous = Vec::new();
            for i in 0..count {
                let spot = layout.spot(count, i);
                assert!(spot.shade > 0. && spot.size >= 1.);
                assert!(!previous.contains(&(spot.x, spot.z)));
                previous.push((spot.x, spot.z));
            }
        }
        Ok(())
    }
}
