//! Each place owns a quarter of the screen, even with a single controller.
//! Keep the projection and clipping local to the quarter (versus_panel.toml).
use super::*;
use crate::render::letters::Letters;
use capsule_model::text::TextFile;

unsafe extern "C" {
    fn versus_view(place: i32);
}

pub(super) struct Names {
    font: TextFile,
    rows: Vec<Vec<char>>,
    page: usize,
    column: usize,
    row: usize,
    pub text: String,
    original: String,
    limit: usize,
    label: Letters,
    lines: Vec<Letters>,
    chosen: Letters,
}

impl Names {
    pub fn new(game: &Game) -> Result<Self> {
        let font = collection::text_file(game, "msg00.mdt")?;
        let count = game.table("versus_letters")?.rows.len();
        let mut rows = Vec::new();
        for i in 0..count {
            let letters = collection::translation(game, "versus_letters", i)?;
            rows.push(letters.chars().collect::<Vec<_>>());
        }
        ensure!(
            count >= 3 && count % 3 == 0 && rows.iter().all(|r| !r.is_empty()),
            "Versus letter grid"
        );
        let label = collection::letters(game, &font, "PLAYER 1", 0);
        let chosen = collection::letters(game, &font, "A", 0);
        let mut names = Self {
            font,
            rows,
            page: 0,
            column: 0,
            row: 1,
            text: String::new(),
            original: String::new(),
            limit: (6. / game.library.letter_width) as usize,
            label,
            lines: Vec::new(),
            chosen,
        };
        names.reset(game, "PLAYER 1");
        Ok(names)
    }
    pub fn reset(&mut self, game: &Game, name: &str) {
        self.original = if name.is_empty() { "PLAYER 1" } else { name }
            .chars()
            .take(self.limit)
            .collect();
        self.text = self.original.clone();
        self.column = 0;
        self.page = 0;
        self.row = 1;
        self.refresh(game);
    }
    fn letter(&self) -> char {
        let row = &self.rows[self.page * 3 + self.row];
        row[self.column % row.len()]
    }
    pub fn input(&mut self, game: &Game, b: u32) {
        if b & TRIANGLE != 0 {
            self.text = self.original.clone();
        }
        if b & SQUARE != 0 && self.rows.len() > 3 {
            self.page = (self.page + 1) % (self.rows.len() / 3);
            self.column = match (self.page, self.column) {
                (0, 26..=38) => self.column + 20,
                (2, 46..=58) => self.column - 20,
                _ => 0,
            };
        }
        let step = i32::from(b & RIGHT != 0) - i32::from(b & LEFT != 0);
        self.column = wrap(self.column, step, self.rows[self.page * 3].len());
        if b & UP != 0 {
            self.row = self.row.saturating_sub(1);
        }
        if b & DOWN != 0 {
            self.row = (self.row + 1).min(2);
        }
        if self.letter() == '□' {
            self.row = 1;
        }
        if b & CIRCLE != 0 {
            self.text.pop();
        } else if b & CROSS != 0 {
            if self.text.chars().count() >= self.limit {
                self.text.pop();
            }
            self.text.push(self.letter());
        }
        self.refresh(game);
    }
    fn refresh(&mut self, game: &Game) {
        self.label = collection::letters(game, &self.font, &self.text, 0);
        self.chosen = collection::letters(game, &self.font, &self.letter().to_string(), 0);
        self.lines.clear();
        for row in &self.rows[self.page * 3..self.page * 3 + 3] {
            let text: String = (-8..=8)
                .map(|i| {
                    let c = row[wrap(self.column, i, row.len())];
                    if c == '□' { ' ' } else { c }
                })
                .collect();
            self.lines.push(Letters::new(
                &self.font,
                game.library.palettes.values().next().expect("Story palette"),
                &self.font.write(&text),
                1.,
                0,
            ));
        }
    }
    fn plate(&self, art: &Pieces, cam: Mat4, entering: bool, tick: u32) {
        let right = screen::held(cam, 1.);
        let (x, y) = if entering {
            (33.9433, 79.3345)
        } else {
            (113.6508, 99.4124)
        };
        art.draw(104, 0, at(x, y, -330.), right, false);
        if entering {
            art.draw(
                105,
                ((tick % 120) * 7 / 120) as usize,
                at(x, 63.2975, -329.5),
                right,
                false,
            );
        }
        let p = right.project_point3(Vec3::new(x - 74.4333, y - 1.0145, -329.));
        self.label.draw(
            usize::MAX,
            [480. * (1. + p.x) - 32., 272. * (1. - p.y) - 32.],
            2.7,
            46.4,
        );
    }
    fn grid(&self, ui: &mut Ui, art: &Pieces, cam: Mat4) {
        let step = 55.52;
        let colors = [[13, 182, 20, 255], [15, 91, 209, 255], [209, 130, 15, 255]];
        for (i, ink) in colors.into_iter().enumerate() {
            for col in -8..=8 {
                let x = 480. + step * col as f32;
                let y = 246. + 65. * i as f32;
                ui.rect([x - 25., y - 24., 50., 48.], ink);
            }
        }
        ui.submit();
        for (i, line) in self.lines.iter().enumerate() {
            let offset = if self.limit > 6 { 19. } else { 0. };
            line.draw(
                usize::MAX,
                [480. - step * 8. - 32. + offset, 214. + 65. * i as f32],
                2.7,
                step,
            );
        }
        let y = 246. + 65. * self.row as f32;
        ui.rounded([437., y - 43., 86., 86.], 43., [0, 0, 0, 255]);
        ui.rounded([444., y - 36., 72., 72.], 36., [14, 112, 41, 255]);
        ui.submit();
        self.chosen
            .draw(1, [if self.limit > 6 { 460. } else { 439. }, y - 41.], 3.42, 0.);
        // Keep the disc's purple plate, hiding the two GameCube legend joints.
        art.draw_except(99, 0, at(0., -110.602, -400.), cam, false, &[1, 2]);
        for (x, y, key, text) in [
            (189., 446., CROSS, "Letter"),
            (397., 446., CIRCLE, "Erase"),
            (618., 446., TRIANGLE, "Recall"),
            (503., 499., START, "Next"),
        ] {
            prompt(ui, x, y, key, text);
        }
        if self.rows.len() > 3 {
            prompt(ui, 295., 499., SQUARE, "Page");
        }
    }
}

// Coordinates are local to a 480 x 272 viewport. Use the existing caps at
// the disc's larger quarter-panel scale so the labels stay legible.
fn prompt(ui: &mut Ui, x: f32, y: f32, key: u32, text: &str) {
    let label = match key {
        START => "START",
        SELECT => "SELECT",
        _ => "",
    };
    let half = if label.is_empty() { 23. } else { 44. };
    ui.rounded([x - half, y - 22., half * 2., 44.], 22., [84, 66, 146, 255]);
    if label.is_empty() {
        ui.pad_symbol(x, y, key, 40.);
    } else {
        ui.centred(x, y - 15., 26., label, WHITE);
    }
    let x = x + half + 6.;
    for (dx, dy) in [(-2., 0.), (2., 0.), (0., -2.), (0., 2.)] {
        ui.text(x + dx, y - 21. + dy, 38., text, [8, 48, 117, 255]);
    }
    ui.text(x, y - 21., 38., text, WHITE);
}

impl Room {
    pub(super) fn affordable(&self, seat: usize) -> bool {
        let force = self.seats.forces[seat];
        force.is_none()
            || !self
                .setup
                .funded(
                    force,
                    self.setup.energy[seat % 2],
                    usize::from(seat != self.seats.player),
                )
                .is_empty()
    }
    pub(super) fn choices(&self, game: &Game, ui: &mut Ui, cam: Mat4) {
        screen::clear_depth();
        for seat in 0..4 {
            unsafe { versus_view(seat as i32) }
            self.quarter(game, ui, cam, seat);
            ui.submit();
        }
        unsafe { versus_view(-1) }
        ui.rect([478., 0., 4., 544.], [0, 0, 0, 255]);
        ui.rect([0., 270., 960., 4.], [0, 0, 0, 255]);
    }
    fn quarter(&self, game: &Game, ui: &mut Ui, cam: Mat4, seat: usize) {
        let cpu = seat != self.seats.player;
        let stage = !cpu && self.page == Page::Stage;
        let name = !cpu && self.page == Page::Name;
        let active = seat == self.cursor;
        let choosing = active && matches!(self.page, Page::Computers | Page::Forces);
        let closed = self.seats.closed[seat];
        let look = if closed {
            0
        } else if stage {
            4
        } else if name {
            2
        } else if choosing || !cpu {
            3
        } else {
            1
        };
        self.art
            .draw(98, look, at(0., 0., -1442.) * size(ASPECT * 0.75, 1.), cam, false);
        if closed {
            return;
        }
        let badge = if cpu { 48 } else { 49 };
        self.art
            .draw(badge, 0, at(-156., 72., -280.) * size(0.43, 0.43), cam, false);
        if !cpu {
            self.names.plate(&self.art, cam, name, self.age);
        }
        if name {
            self.art
                .draw(27, 0, at(0., 33.5504, -270.) * word_beat(self.age), cam, false);
            self.names.grid(ui, &self.art, cam);
            return;
        }
        if stage {
            self.stage(cam);
            prompt(ui, 112., 500., CIRCLE, "Back");
            prompt(ui, 666., 500., CROSS, "Battle");
        } else if choosing || self.seats.forces[seat].is_some() || self.page == Page::Seats {
            let force = self.seats.forces[seat];
            let energy = self.setup.energy[seat % 2];
            let paid = self.setup.funded(force, energy, usize::from(cpu));
            if let Some(panel) = &self.panel {
                panel.quarter(game, &self.setup, force, paid.len(), cpu);
            }
            let left = screen::held(cam, -1.);
            let mark = if cpu { 25. } else { 0. };
            self.art.draw(
                155,
                (self.age as usize / 2) % 14,
                at(-74.7156 + mark, 99.0257, -330.25),
                left,
                false,
            );
            let x = -23.7105 + mark;
            self.art.draw(154, seat % 2, at(x, 101.4205, -331.), left, false);
            self.art.draw(159, 0, at(x, 109.1751, -329.), left, false);
            let last = energy.max(1).ilog10();
            for j in 0..=last {
                self.art.draw(
                    157 + seat % 2,
                    (energy / 10u32.pow(j) % 10) as usize,
                    at(x + 13.0633 * (0.5 * last as f32 - j as f32), 90.2286, -329.),
                    left,
                    false,
                );
            }
            if choosing {
                if cpu {
                    ui.text(
                        650.,
                        35.,
                        36.,
                        &format!("L / R    Skill {}", self.setup.skill),
                        [26, 45, 87, 255],
                    );
                    prompt(ui, 190., 500., CIRCLE, "Back");
                    prompt(ui, 651., 500., CROSS, "Confirm");
                } else {
                    for (x, key, label) in [
                        (58., SELECT, "Rules"),
                        (281., TRIANGLE, "Edit"),
                        (496., CROSS, "Confirm"),
                        (747., SQUARE, "CPU"),
                    ] {
                        prompt(ui, x, 500., key, label);
                    }
                }
            }
        }
        if choosing || stage {
            self.art.draw(
                if stage { 30 } else { 28 },
                0,
                at(0., 53.2519, -270.) * word_beat(self.age),
                cam,
                false,
            );
            if self.age & 32 == 0 {
                self.art.draw(6, 0, at(0., -13.5934, -330.), cam, false);
            }
        }
        if self.page == Page::Seats && active {
            for rect in [
                [0., 0., 960., 8.],
                [0., 536., 960., 8.],
                [0., 0., 8., 544.],
                [952., 0., 8., 544.],
            ] {
                ui.rect(rect, GOLD);
            }
            prompt(ui, 154., 500., CIRCLE, "Back");
            prompt(ui, 556., 500., CROSS, if cpu { "Choose CPU" } else { "My force" });
        }
    }

    pub(super) fn confirm(
        &mut self,
        game: &Game,
        pad: &mut Pad,
        ui: &mut Ui,
        audio: &mut Audio<'_>,
    ) -> Result<Option<bool>> {
        let mut yes = true;
        let mut accepted = None;
        checkpoint!("Versus: confirming force");
        audio.sound(122);
        for tick in 1u32.. {
            ui.begin();
            self.draw(game, ui)?;
            self.panel.as_ref().context("Versus question")?.ask(
                ui,
                tick,
                yes,
                accepted.is_some() && tick / 4 % 2 == 1,
            );
            #[cfg(all(feature = "preview", not(target_os = "vita")))]
            if preview_capture() && tick == 16 {
                screenshot(ui, "force-confirm.ppm")?;
            }
            ui.finish();
            pad.read();
            if pad.pressed & QUIT != 0 {
                return Ok(None);
            }
            if let Some(start) = accepted {
                if tick >= start + 24 {
                    return Ok(Some(true));
                }
                continue;
            }
            if pad.pressed & (LEFT | RIGHT | UP | DOWN) != 0 {
                yes = !yes;
                audio.sound(119);
            }
            let confirm = tick >= 10 && pad.pressed & (CROSS | START) != 0;
            if pad.pressed & CIRCLE != 0 || confirm && !yes {
                audio.sound(123);
                return Ok(Some(false));
            }
            if confirm {
                accepted = Some(tick);
            }
        }
        unreachable!()
    }
}
