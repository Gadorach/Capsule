use super::*;
use crate::render::screen::{self, Pieces};
use std::collections::BTreeMap;

unsafe extern "C" {
    fn trade_view(side: i32);
}

#[derive(serde::Deserialize)]
struct Part {
    piece: usize,
    kind: usize,
    number: usize,
    place: [f32; 3],
}

fn parts(game: &Game, name: &str) -> Result<Vec<Part>> {
    game.table(name)?
        .rows
        .iter()
        .map(|r| Ok(toml::Value::Table(r.clone()).try_into()?))
        .collect()
}

struct Label {
    text: Letters,
    advance: f32,
    frame: u64,
    position: [f32; 2],
}
pub(super) struct Board<'a> {
    art: Pieces,
    font: &'a TextFile,
    side: Vec<Part>,
    row: Vec<Part>,
    middle: Vec<Part>,
    review_age: usize,
    names: BTreeMap<(usize, Pick, usize, bool), Label>,
    owners: [Option<Letters>; 2],
}

impl<'a> Board<'a> {
    pub(super) fn new(game: &Game, font: &'a TextFile) -> Result<Self> {
        let side = parts(game, "trade_side")?;
        let row = parts(game, "trade_row")?;
        let middle = parts(game, "trade_middle")?;
        ensure!(
            row.iter().all(|p| p.kind != 13 || p.number < 4),
            "Invalid trade number layout"
        );
        let scene = screen::scene(&game.library, "trade00_mdl.arc")?;
        ensure!(scene.pieces.len() > 65, "Incomplete trade art");
        let art = Pieces::new(scene, |i| match i {
            0 | 1 | 6..=10 | 12 | 21 => 4,
            2 | 3 => 6,
            4 => 10,
            5 => 44,
            20 | 67..=69 => 2,
            24 | 25 => 36,
            11 | 13..=19 | 22 | 23 | 26..=39 | 58..=66 | 71 | 75 | 77 => 1,
            _ => 0,
        });
        Ok(Self {
            art,
            font,
            side,
            row,
            middle,
            review_age: 0,
            names: Default::default(),
            owners: [None, None],
        })
    }

    fn bar(&self, ui: &mut Ui) {
        let camera = opengl::perspective(30f32.to_radians(), ASPECT, 1., 2000.);
        for part in self.middle.iter().filter(|p| p.piece == 23) {
            let stretch = Affine3A::from_scale(Vec3::new(ASPECT * 0.75, 1., 1.));
            self.art.draw(
                23,
                0,
                stretch * Affine3A::from_translation(part.place.into()),
                camera,
                false,
            );
        }
        // The original mesh joins the divider and the strip. Terminate
        // the divider at the upper seam so the controls share a clear row.
        ui.rect([0., 486., 960., 3.], [243, 243, 243, 255]);
        ui.rect([0., 489., 960., 55.], [179, 179, 179, 255]);
    }

    pub(super) fn files(&self, ui: &mut Ui, first: Option<usize>, cursor: usize) {
        let camera = opengl::perspective(30f32.to_radians(), 2. / 3., 1., 2000.);
        for i in 0..2 {
            unsafe { trade_view(i as i32) }
            let active = i == usize::from(first.is_some());
            let file = if i == 0 { first.unwrap_or(cursor) } else { cursor };
            for p in &self.side {
                let look = match p.piece {
                    0 | 12 => {
                        if active {
                            0
                        } else {
                            3
                        }
                    }
                    19 => 0,
                    22 if active || i == 0 => 0,
                    20 => i,
                    21 if active || i == 0 => file,
                    _ => continue,
                };
                self.art.draw(
                    p.piece,
                    look,
                    Affine3A::from_translation(p.place.into()),
                    camera,
                    false,
                );
            }
            for row in 0..4 {
                let y = 31. - row as f32 * 21.;
                let at = |z| {
                    Affine3A::from_translation(Vec3::new(0., y, z))
                        * Affine3A::from_scale(Vec3::new(1., 1.65, 1.))
                };
                self.art
                    .draw(1, if active { 0 } else { 3 }, at(-365.), camera, false);
                if row == file && (active || i == 0) {
                    // Piece 27 has its own local offset relative to a
                    // stock row; centre it on this taller file row.
                    let highlight = Affine3A::from_translation(Vec3::new(0., y + 6.9, -364.8))
                        * Affine3A::from_scale(Vec3::new(1., 1.44, 1.));
                    self.art.draw(27, 0, highlight, camera, false);
                }
            }
            unsafe { trade_view(-1) }
        }
        self.bar(ui);
        ui.prompt(314., 516., CIRCLE, "Back");
        ui.prompt(530., 516., CROSS, "Choose player");
    }

    fn answers(&mut self, ui: &mut Ui, controls: &Controls) {
        let Phase::Review { yes } = controls.phase else {
            self.review_age = 0;
            return;
        };
        self.review_age = (self.review_age + 1).min(35);
        // Fit both boxes, their contents and the spinning answer gears
        // between the seventh offer row (411) and the legend (486).
        let camera = Mat4::from_translation(Vec3::new(0., -38. / 272., 0.))
            * Mat4::from_scale(Vec3::new(1., 0.74, 1.))
            * opengl::perspective(30f32.to_radians(), ASPECT, 1., 2000.);
        for p in &self.middle {
            if !(27..=30).contains(&p.kind) {
                continue;
            }
            let side = if p.kind == 28 { p.number / 2 } else { p.number };
            let selected = side < controls.active || side == controls.active && yes;
            let mut pos = Vec3::from(p.place);
            pos.x += if side == 0 { -20. } else { 20. };
            let mut turn = 0.;
            let look = match p.kind {
                27 => self.review_age,
                _ if self.review_age < 10 => continue,
                28 => usize::from(side < controls.active && p.number % 2 == 0 && ui.frames & 4 != 0),
                _ if side > controls.active => continue,
                _ => {
                    if !selected {
                        pos.x += 40.;
                    }
                    if p.kind == 29 {
                        turn = -2.8125 * (ui.frames % 128) as f32;
                        side
                    } else {
                        0
                    }
                }
            };
            let mut pose = Affine3A::from_translation(pos);
            if p.kind == 29 {
                // Keep the spinning gear circular after fitting the panel.
                pose *= Affine3A::from_scale(Vec3::new(0.74, 1., 1.));
            }
            pose *= Affine3A::from_rotation_z(turn.to_radians());
            self.art.draw(p.piece, look, pose, camera, false);
        }
    }

    pub(super) fn draw(
        &mut self,
        game: &Game,
        ui: &mut Ui,
        sides: &[Side; 2],
        controls: &Controls,
    ) -> Result<()> {
        let review = controls.phase != Phase::Choose;
        let camera = opengl::perspective(30f32.to_radians(), 2. / 3., 1., 2000.);
        let pulse = (ui.frames % 120) as f32 * std::f32::consts::TAU / 120.;
        for (i, side) in sides.iter().enumerate() {
            let tab = if review { 3 } else { side.tab };
            let list = &side.lists[side.tab];
            let first = if review { 0 } else { list.first };
            let items = if review { &side.picks } else { &list.rows };
            let count = if review { MAX_OFFER } else { ROWS };
            let active = controls.active == i;
            let crystals = side
                .picks
                .iter()
                .filter(|p| matches!(p, Pick::Crystal(_)))
                .count();
            let counts = [side.picks.len(), side.picks.len() - crystals, crystals, MAX_OFFER];
            let selected = active && !review && !items.is_empty();
            let offset = i as f32 * 480.;
            let stock = &side.player.stock;
            // Build labels before changing the viewport, including on errors.
            self.owners[i].get_or_insert_with(|| collection::letters(game, self.font, &side.player.name, 0));
            for (row, &pick) in items.iter().skip(first).take(count).enumerate() {
                let ink = if !pick.available(game, stock) {
                    14
                } else if !review && side.picks.contains(&pick) {
                    23
                } else {
                    [10, 11, 12, 12][tab]
                };
                let code = matches!(pick, Pick::Crystal(_)) && side.codes;
                let key = (i, pick, ink, code);
                let label = match self.names.entry(key) {
                    std::collections::btree_map::Entry::Occupied(e) => e.into_mut(),
                    std::collections::btree_map::Entry::Vacant(e) => {
                        let name = label(game, stock, pick, code)?;
                        let advance = (265. / name.chars().count().max(1) as f32).min(19.);
                        e.insert(Label {
                            text: collection::letters(game, self.font, &name, ink),
                            advance,
                            frame: ui.frames,
                            position: [0.; 2],
                        })
                    }
                };
                label.frame = ui.frames;
                label.position = [offset + 101., 178.5 + 34.1 * row as f32];
            }
            unsafe { trade_view(i as i32) }
            let draw = |id, look, pos: Vec3, angle: f32| {
                let at = Affine3A::from_translation(pos) * Affine3A::from_rotation_z(angle.to_radians());
                self.art.draw(id, look, at, camera, false);
            };
            for part in &self.side {
                let mut pos: Vec3 = part.place.into();
                let mut angle = 0.;
                let mut piece = part.piece;
                let look = match part.kind {
                    1 => tab,
                    2 => {
                        angle = -1.40625 * (ui.frames % 256) as f32;
                        0
                    }
                    3 => i,
                    4 => {
                        piece = if side.rarity { 9 } else { 10 };
                        tab
                    }
                    5 => {
                        piece = [15, 14, 16, 17][tab];
                        0
                    }
                    6 if part.number == 2 => tab,
                    8 => side.file,
                    25 => counts.get(part.number).copied().unwrap_or(MAX_OFFER),
                    22 if review => continue,
                    7 | 10 | 11 | 26 => continue,
                    _ => 0,
                };
                if piece == 17 {
                    pos.x = 39.;
                }
                draw(piece, look, pos, angle);
            }
            for row in 0..count {
                let shift = Vec3::Y * (-12.3 * row as f32);
                let index = first + row;
                let chosen = selected && index == list.current;
                let item = items.get(index).copied();
                let picked = !review && item.is_some_and(|p| side.picks.contains(&p));
                // Draw the two highlights beneath the plates, digits and
                // colour icons. The disc lists the pick highlight last.
                for p in self.row.iter().filter(|p| p.kind == 1) {
                    draw(p.piece, tab, Vec3::from(p.place) + shift, 0.);
                }
                let Some(pick) = item else { continue };
                if chosen && let Some(cursor) = self.side.iter().find(|p| p.kind == 11) {
                    let at = Affine3A::from_translation(Vec3::from(cursor.place) + shift);
                    self.art.paint(
                        cursor.piece,
                        0,
                        at,
                        camera,
                        false,
                        [1., 1., 1., 0.75 + 0.25 * pulse.cos()],
                    );
                }
                if picked && let Some(p) = self.row.iter().find(|p| p.kind == 21) {
                    draw(p.piece, 0, Vec3::from(p.place) + shift, 0.);
                }
                let (id, col, level) = match pick {
                    Pick::Borg(n) => {
                        let u = &stock.units[n];
                        (&u.borg, &u.colour, Some(u.level + 1))
                    }
                    Pick::Crystal(n) => {
                        let (id, c, _) = &stock.crystals[n];
                        (id, c, None)
                    }
                };
                let colour = colour_index(col);
                for part in &self.row {
                    let mut pos = Vec3::from(part.place) + shift;
                    let mut piece = part.piece;
                    let look = match part.kind {
                        12 => {
                            if chosen {
                                4
                            } else if picked {
                                5
                            } else {
                                tab
                            }
                        }
                        13 => (index + 1) / [1000, 100, 10, 1][part.number] % 10,
                        14 if !side.rarity => {
                            if let Some(n) = level
                                && n < 10
                            {
                                if part.number == 0 {
                                    continue;
                                }
                                pos.x = 52.5;
                            }
                            let digit = level.map_or(10, |n| if part.number == 0 { n / 10 } else { n % 10 });
                            digit + 11 * if picked { 1 } else { tab }
                        }
                        15 if colour > 0 => {
                            piece = [0, 33, 29, 30, 31, 32][colour];
                            0
                        }
                        20 if side.rarity => {
                            let Some((_, rarity)) = game.index.collection.get(id) else {
                                continue;
                            };
                            piece = 34 + usize::from(rarity[colour]);
                            0
                        }
                        _ => continue,
                    };
                    if chosen && part.kind == 12 {
                        self.art.paint(
                            piece,
                            look,
                            Affine3A::from_translation(pos),
                            camera,
                            false,
                            [1., 1., 1., 0.5 + 0.5 * pulse.sin()],
                        );
                    } else {
                        draw(piece, look, pos, 0.);
                    }
                }
            }
            if !review && ui.frames % 71 < 50 {
                for arrow in self.side.iter().filter(|p| p.kind == 26) {
                    if (arrow.number == 0 && first > 0) || (arrow.number == 1 && first + count < items.len())
                    {
                        draw(arrow.piece, 0, arrow.place.into(), 180. * arrow.number as f32);
                    }
                }
            }
            unsafe { trade_view(-1) }
        }
        self.names.retain(|_, v| v.frame == ui.frames);
        for label in self.names.values() {
            label.text.draw(usize::MAX, label.position, 1., label.advance);
        }
        for (i, side) in sides.iter().enumerate() {
            let x = i as f32 * 480.;
            if review {
                ui.centred(x + 397., 44., 21., "OFFER", [132, 45, 80, 255]);
            }
            self.owners[i]
                .as_ref()
                .unwrap()
                .draw(usize::MAX, [x + 134., 56.], 1.05, 20.);
            let list = &side.lists[side.tab];
            if (review && side.picks.is_empty()) || (!review && list.rows.is_empty()) {
                ui.rect([x + 87., 276., 306., 42.], DARK);
                ui.centred(
                    x + 240.,
                    284.,
                    23.,
                    if review { "Giving nothing" } else { "No items here" },
                    WHITE,
                );
            }
            let active = controls.phase != Phase::Done && controls.active == i;
            if active {
                ui.rect([x, 0., 480., 5.], GOLD);
            }
            let text = match controls.phase {
                Phase::Done => "SAVED",
                Phase::Review { .. } if active => "APPROVE?",
                Phase::Review { .. } if controls.active == 1 => "AGREED",
                Phase::Review { .. } => "WAIT",
                Phase::Choose if active => "CHOOSING",
                Phase::Choose => "WAIT",
            };
            ui.rect([x + 203., 13., 115., 31.], DARK);
            ui.centred(x + 260., 17., 22., text, if active { GOLD } else { WHITE });
        }
        self.answers(ui, controls);
        self.bar(ui);
        match controls.phase {
            Phase::Choose => {
                let side = &sides[controls.active];
                let list = &side.lists[side.tab];
                let locked = list
                    .rows
                    .get(list.current)
                    .is_some_and(|p| !p.available(game, &side.player.stock));
                if locked {
                    ui.menu_word(21., 514., "Assigned to a force");
                } else if side.tab == 2 {
                    ui.prompt(43., 514., SELECT, "Crystal codes");
                } else {
                    ui.prompt(39., 514., TRIANGLE, "Level / rarity");
                }
                ui.prompt(234., 514., SQUARE, "Switch player");
                ui.prompt(430., 514., CROSS, "Add / remove");
                ui.prompt(662., 514., START, "Review");
                ui.prompt(823., 514., CIRCLE, "Back");
            }
            Phase::Review { .. } => {
                if self.review_age >= 10 {
                    for i in 0..2 {
                        let label = if controls.active == i {
                            "Approve this trade?"
                        } else if i == 0 {
                            "Agreed"
                        } else {
                            "Waiting"
                        };
                        ui.centred(240. + 480. * i as f32, 420., 22., label, WHITE);
                    }
                }
                ui.menu_word(136., 516., "Left / Right   Choose");
                ui.prompt(382., 516., CROSS, "Confirm");
                ui.prompt(626., 516., CIRCLE, "Edit offers");
            }
            Phase::Done => {
                ui.menu_word(175., 514., "Trade complete. Both player files saved.");
                ui.prompt(627., 514., CROSS, "Return to the desk");
            }
        }
        Ok(())
    }
}

fn label(game: &Game, stock: &Stock, pick: Pick, code: bool) -> Result<String> {
    match pick {
        Pick::Borg(i) => Ok(game.index.entries[&stock.units[i].borg].name.clone()),
        Pick::Crystal(i) => {
            let (id, colour, n) = &stock.crystals[i];
            let letter = |index| collection::translation(game, "crystal_letters", index);
            let part = letter(15 + *n as usize)?;
            if code {
                let number = crate::campaign::number(&game.table("borg_list")?.values, id.as_str()) as usize;
                let mut text = letter(colour_index(colour))?;
                for place in [100, 10, 1] {
                    text += &letter(6 + number / place % 10)?;
                }
                text.push_str(&part);
                Ok(text)
            } else {
                Ok(format!("{} {part}", game.index.entries[id].name))
            }
        }
    }
}
