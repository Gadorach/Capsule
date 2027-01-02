//! The sheet's scenery, fighter and boards use separate cameras. The rows
//! and text indices come from the disc; hints use the Vita controls.
use super::*;
use capsule_content::definition::borg::{BorgDefinition, BorgSheet};
use capsule_model::text::TextToken;
mod crystal;
pub(in super::super) use crystal::inspect_crystal;

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Strengths,
    Attacks,
    Story,
}
struct Label {
    words: Letters,
    point: [f32; 2],
    px: f32,
}
impl Label {
    fn draw(&self) {
        self.words.draw(usize::MAX, self.point, self.px / 20., self.px);
    }
}
struct Sheet {
    buttons: screen::AttackButtons,
    art: Pieces,
    parts: Vec<Part>,
    name: Label,
    labels: Vec<(Page, Label)>,
    pages: Vec<Page>,
    attacks: Vec<(usize, usize)>,
    stats: BorgSheet,
    number: usize,
    rarity: usize,
    energy: usize,
    health: usize,
    level: usize,
    experience: usize,
    colour: usize,
    page: usize,
    tick: u32,
    pitch: f32,
    turn: f32,
    rest: u32,
}

impl Sheet {
    fn new(game: &Game, e: &Entry, borg: &BorgDefinition, font: &TextFile) -> Result<Self> {
        let stats = borg.sheet.clone();
        let art = Pieces::new(screen::scene(&game.library, "d001_mdl.arc")?, |id| match id {
            6 | 11 => 10,
            22 => 6,
            23 => 11,
            28 => 3,
            30 => 27,
            40..=42 => 5,
            0..=32 => 1,
            _ => 0,
        });
        let messages = text_file(game, "sh_msg.mdt")?;
        let spacing = game.library.letter_width;
        let palette = game
            .library
            .palettes
            .values()
            .next()
            .context("Missing sheet palette")?;
        let mut labels = Vec::new();
        let mut add = |page, words: &[TextToken], x: f32, y: f32, px: f32, room: f32, centre: bool| {
            let columns = width(words, spacing);
            let mut px = px.min(room / columns.max(1.));
            let mut y = y;
            if page == Page::Story {
                // The four rotating fasteners sweep y=134..162 and
                // 455..483. Fit whole 24-unit line boxes between them.
                let lines = 1 + words.iter().filter(|&&w| w == TextToken::Line).count();
                let height = lines as f32 * capsule_model::text::LETTER_SIZE / 20.;
                px = px.min(282. / height);
                y -= height * px * 0.5;
            }
            let left = if centre { x - (columns * px) * 0.5 } else { x };
            labels.push((
                page,
                Label {
                    words: Letters::new(
                        &messages,
                        palette,
                        words,
                        spacing,
                        if page == Page::Story { 9 } else { 8 },
                    ),
                    point: [left, y],
                    px,
                },
            ));
        };
        for (table, index, top) in [
            ("affinity_names", e.tribe as i32, 125.),
            ("borg_styles", stats.style, 163.),
            ("borg_jumps", stats.jump, 469.),
        ] {
            if index >= 0 {
                let line = translation(game, table, index as usize)?;
                add(
                    Page::Strengths,
                    &messages.write(&line),
                    765.,
                    top,
                    19.,
                    225.,
                    true,
                );
            }
        }
        let group = e.number - 1;
        if let Some(words) = messages.groups.first().and_then(|g| g.get(group)) {
            add(Page::Story, words, 606., 308.5, 23., 255., false);
        }
        let mut pages = vec![Page::Strengths];
        let mut attacks = Vec::new();
        if e.owned {
            for (slot, &mark) in stats.attacks.iter().take(5).enumerate() {
                if mark < 0 {
                    continue;
                }
                if let Some(words) = messages.groups.get(1).and_then(|g| g.get(group * 5 + slot)) {
                    add(
                        Page::Attacks,
                        words,
                        654.,
                        159. + attacks.len() as f32 * 76.3,
                        19.,
                        223.,
                        false,
                    );
                }
                attacks.push((slot, mark as usize));
            }
            if !attacks.is_empty() {
                pages.push(Page::Attacks);
            }
        }
        pages.push(Page::Story);
        let name = font.write(&e.name);
        let px = 32f32.min(345. / width(&name, spacing).max(1.));
        let name = Label {
            words: Letters::new(font, palette, &name, spacing, 8),
            point: [175., 39.],
            px,
        };
        let colour = if borg.energy_cost.contains_key("normal") {
            "normal"
        } else {
            &borg.default_colour
        };
        Ok(Self {
            buttons: screen::AttackButtons::new(),
            art,
            parts: parts(game, "borg_sheet")?,
            name,
            labels,
            pages,
            attacks,
            stats,
            number: e.number,
            rarity: e.rarity,
            energy: borg.energy_cost.get(colour).copied().unwrap_or(0) as usize,
            health: borg.health_at(colour, 0).unwrap_or_default() as usize,
            level: 1,
            experience: 0,
            colour: 0,
            page: 0,
            tick: 0,
            pitch: 11.25,
            turn: 0.,
            rest: 0,
        })
    }
    fn input(&mut self, pad: &Pad, figure: &mut Figure, audio: &mut Audio<'_>) -> Result<()> {
        let b = pad.pressed;
        if b & (LEFT | RIGHT | L | R) != 0 {
            self.page = wrap(
                self.page,
                if b & (RIGHT | R) != 0 { 1 } else { -1 },
                self.pages.len(),
            );
            audio.sound(119);
        }
        let movement = stick(pad.look[0], pad.look[1]);
        self.pitch += movement.y * 2.109375;
        self.turn += movement.x * 2.109375;
        self.rest = self.rest.saturating_sub(1);
        if b & (SQUARE | TRIANGLE) != 0 {
            self.pitch = 11.25;
            self.turn = 0.;
            self.rest = 0;
            figure.borg.play("idle")?;
        } else if b & CROSS != 0
            && self.rest == 0
            && figure
                .borg
                .unit()
                .profile()
                .borg
                .sequences
                .contains_key("victory")
        {
            figure.borg.play("victory")?;
            self.rest = 60;
        }
        Ok(())
    }
    fn ground(art: &Pieces, parts: &[Part], tick: u32, ui: &mut Ui) -> Mat4 {
        ui.overlay([64, 166, 192, 255]);
        let camera = opengl::perspective(30f32.to_radians(), ASPECT, 1., 10000.);
        let ground = Affine3A::from_rotation_x(29.99817f32.to_radians());
        for part in parts.iter().filter(|p| p.kind <= 1) {
            let [x, y, z] = part.place;
            if part.kind == 1 {
                let x = (x + 6000. - (tick % 800) as f32 * 10.).rem_euclid(8000.) - 6000.;
                for dx in [0., 8000.] {
                    art.draw(1, 0, at(x + dx, y, z) * ground, camera, false);
                }
            } else {
                art.draw(part.piece, 0, at(x, y, z) * ground * size(1.4, 1.), camera, false);
            }
        }
        camera
    }
    fn draw(&mut self, figure: &mut Figure, ui: &mut Ui) -> Result<()> {
        self.tick = self.tick.wrapping_add(1);
        let camera = Self::ground(&self.art, &self.parts, self.tick, ui);
        let pitch = self.pitch.to_radians();
        let centre = Vec3::Y * (self.stats.height * self.stats.size);
        let eye = centre + 316.2 * Vec3::new(0., pitch.sin(), pitch.cos());
        let up = Vec3::new(0., pitch.cos(), -pitch.sin());
        let view = Mat4::from_translation(Vec3::new(-0.24, 0.065, 0.))
            * Mat4::from_scale(Vec3::new(0.88, 0.88, 1.))
            * opengl::perspective(41f32.to_radians(), ASPECT, 1., 8000.)
            * view::look_at_mat4(eye, centre, up);
        let depth = -200. * (1. - (self.tick.min(16) as f32 / 16.));
        let place = at(-60., self.stats.rise, depth)
            * Affine3A::from_rotation_y(self.turn.to_radians())
            * Affine3A::from_scale(Vec3::splat(self.stats.size.max(0.001)));
        figure.draw(view, place);
        figure.borg.advance(place)?;
        self.board(camera);
        self.name.draw();
        for (page, label) in &self.labels {
            if *page == self.pages[self.page] {
                label.draw();
            }
        }
        ui.menu_word(64., 519., "Left/Right   Page");
        ui.menu_word(244., 519., "Right stick   Rotate");
        ui.prompt(480., 519., CROSS, "Pose");
        ui.prompt(630., 519., SQUARE, "Reset");
        ui.prompt(784., 519., CIRCLE, "Back");
        Ok(())
    }
    fn board(&self, camera: Mat4) {
        let page = self.pages[self.page];
        let spin = self.tick as f32 * -1.40625;
        for part in self.parts.iter().filter(|p| p.kind > 1) {
            let [mut x, mut y, z] = part.place;
            let id = part.piece;
            let mut look = 0;
            let mut turn = 0.;
            let mut scale = size(1., 1.);
            let rank = part.rank.max(0) as usize;
            if part.kind >= 10 || part.kind == 7 {
                if part.kind >= 10
                    && page
                        != match part.kind {
                            10..=14 => Page::Strengths,
                            15 | 16 => Page::Story,
                            _ => Page::Attacks,
                        }
                {
                    continue;
                }
                x += 180.;
                y *= 0.94;
                scale = size(1., 0.94);
            } else if id == 3 {
                scale = size(ASPECT * 0.75, 1.);
            } else if x < 0. {
                x -= 310.;
            } else {
                x += 310.;
            }
            match part.kind {
                2 => (),
                3 => turn = spin,
                4 if rank < 3 => {
                    look = self.number / 10usize.pow(rank as u32) % 10;
                    x -= 60. * rank as f32;
                }
                4 | 9 if self.colour > 0 && (part.kind == 4 || rank == 0) => look = self.colour - 1,
                5 | 6 => {
                    if part.rank >= 0 {
                        let n = if part.kind == 5 { self.energy } else { self.level };
                        let v = n / 10usize.pow(rank as u32);
                        if v == 0 && rank != 0 {
                            continue;
                        }
                        look = v % 10;
                        x -= 50. * rank as f32;
                    }
                }
                7 if self.tick % 71 < 50 => turn = 180. * rank as f32,
                9 if rank == 1 => look = self.rarity,
                10 if rank != 2 || self.stats.jump >= 0 => (),
                11 if self.stats.flight > 0 => {
                    if rank != 0 {
                        look = (self.stats.flight - 1) as usize;
                    }
                }
                12 | 13 => {
                    let value = if part.kind == 12 {
                        self.health
                    } else {
                        self.experience
                    };
                    let last = value.max(1).ilog10() as usize;
                    if rank > last {
                        continue;
                    }
                    look = value / 10usize.pow(rank as u32) % 10;
                    x += 50. * (last as f32 * 0.5 - rank as f32);
                }
                14 => look = self.stats.strengths.get(rank).copied().unwrap_or(0).max(0) as usize,
                15 => (),
                16 => turn = 22.5 * rank as f32 + spin,
                17..=20 => {
                    let Some(&(slot, mark)) = self.attacks.get(rank) else {
                        continue;
                    };
                    y -= 240. * 0.94 * rank as f32;
                    match part.kind {
                        18 => {
                            self.buttons.draw(slot >= 3, at(x, y, z), camera);
                            continue;
                        }
                        19 => {
                            let button = [1, 2, 3, 0, 3][slot];
                            if button == 0 {
                                continue;
                            }
                            look = button - 1;
                        }
                        20 => look = mark,
                        _ => (),
                    }
                }
                _ => continue,
            }
            self.art.draw(
                id,
                look,
                at(x, y, z) * Affine3A::from_rotation_z(turn.to_radians()) * scale,
                camera,
                false,
            );
        }
    }
}

fn for_unit(game: &Game, stock: &Stock, index: usize, figure: &Figure, font: &TextFile) -> Result<Sheet> {
    let unit = &stock.units[index];
    let list = List::load(game, Some(stock))?;
    let e = list
        .entries
        .iter()
        .find(|e| game.roster[e.roster] == unit.borg)
        .context("No collection number")?;
    let borg = &figure.borg.unit().profile().borg;
    let mut sheet = Sheet::new(game, e, borg, font)?;
    sheet.energy = unit.cost as usize;
    sheet.level = unit.level + 1;
    sheet.experience = unit.experience as usize;
    sheet.colour = colour_index(&unit.colour)?;
    sheet.rarity = borg.rarity.get(&unit.colour).copied().unwrap_or_default() as usize;
    sheet.health = borg
        .health_at(&unit.colour, unit.level as i32)
        .context("Missing borg health")? as usize;
    Ok(sheet)
}

fn colour_index(colour: &str) -> Result<usize> {
    ["normal", "alternate", "gold", "silver", "crystal", "black"]
        .iter()
        .position(|&c| c == colour)
        .context("Unknown borg colour")
}

#[cfg(all(feature = "preview", not(target_os = "vita")))]
pub(super) fn capture_stock(
    game: &Game,
    stock: &mut Stock,
    ui: &mut Ui,
    audio: &mut Audio<'_>,
) -> Result<()> {
    stock.units[0].level = 3;
    let font = text_file(game, "msg00.mdt")?;
    stock.units[0].experience = 75;
    stock.units[0].colour = "gold".to_owned();
    let mut figure = FigureData::reward(game, "pl0615", "gold")?.upload().finish();
    let mut sheet = for_unit(game, stock, 0, &figure, &font)?;
    ensure!(
        sheet.level == 4 && sheet.experience == 75 && sheet.health == 290,
        "Garage instance"
    );
    sheet.tick = 40;
    ui.begin();
    sheet.draw(&mut figure, ui)?;
    screenshot(ui, "sheet-owned.ppm")?;
    ui.finish();
    drop(figure);
    drop(sheet);
    for colour in ["silver", "crystal", "alternate", "black"] {
        stock.units[0].colour = colour.to_owned();
        let mut figure = FigureData::reward(game, "pl0615", colour)?.upload().finish();
        let mut sheet = for_unit(game, stock, 0, &figure, &font)?;
        sheet.tick = 40;
        sheet.turn = 28.;
        ui.begin();
        sheet.draw(&mut figure, ui)?;
        screenshot(ui, &format!("sheet-{colour}.ppm"))?;
        ui.finish();
    }
    let mut pad = Pad {
        script: Some([0, RIGHT, 0, CIRCLE].into()),
        ..Default::default()
    };
    ensure!(
        inspect(game, stock, 0, &mut pad, ui, audio, &font, false)?,
        "Garage sheet"
    );
    crystal::capture(game, stock, ui, audio)
}

pub(in super::super) fn inspect(
    game: &Game,
    stock: &mut Stock,
    index: usize,
    pad: &mut Pad,
    ui: &mut Ui,
    audio: &mut Audio<'_>,
    font: &TextFile,
    editor: bool,
) -> Result<bool> {
    // Keep the actual instance separate from the collection's normal-colour
    // preview cache. Decode on a worker with its own stack.
    let unit = &stock.units[index];
    let data = std::thread::scope(|scope| -> Result<FigureData> {
        let worker = std::thread::Builder::new()
            .stack_size(4 * 1024 * 1024)
            .spawn_scoped(scope, move || {
                crate::game::check_memory()?;
                FigureData::reward(game, unit.borg.as_str(), &unit.colour)
            })?;
        // Keep the last full garage frame visible during the handoff.
        worker
            .join()
            .map_err(|_| anyhow::anyhow!("Fighter loader stopped"))?
    })?;
    let mut figure = data.upload().finish();
    let mut sheet = for_unit(game, stock, index, &figure, font)?;
    Fade::Black(16).enter(ui, |ui, _| sheet.draw(&mut figure, ui))?;
    let mut released = false;
    let mut override_level = unit.story_level;
    let mut editing = false;
    let mut draft = if editor { override_level } else { None };
    let mut repeat = Repeat::default();
    loop {
        pad.read();
        if pad.pressed & QUIT != 0 {
            return Ok(false);
        }
        if editing {
            let b = pad.pressed | repeat.read(pad);
            if b & CIRCLE != 0 {
                draft = override_level;
                editing = false;
                audio.sound(123);
            } else if b & CROSS != 0 {
                override_level = draft;
                editing = false;
                audio.sound(122);
            } else if b & SQUARE != 0 {
                draft = None;
                audio.sound(119);
            } else if b & (LEFT | RIGHT) != 0 {
                let next = wrap(
                    draft.unwrap_or(unit.level),
                    if b & LEFT != 0 { -1 } else { 1 },
                    10,
                );
                if figure
                    .borg
                    .unit()
                    .profile()
                    .borg
                    .health_at(&unit.colour, next as i32)
                    .is_some()
                {
                    draft = Some(next);
                    audio.sound(119);
                } else {
                    audio.sound(125);
                }
            }
        } else if editor && pad.pressed & SELECT != 0 {
            editing = true;
            sheet.page = 0;
            repeat = Repeat::default();
            audio.sound(122);
        } else if pad.pressed & CIRCLE != 0 {
            audio.sound(123);
            Fade::Black(16).leave(ui, |ui, _| sheet.draw(&mut figure, ui))?;
            if editor {
                stock.units[index].story_level = override_level;
            }
            return Ok(true);
        } else {
            released |= stick(pad.look[0], pad.look[1]).length_squared() == 0.;
            if !released {
                pad.look = [128; 2];
            }
            sheet.input(pad, &mut figure, audio)?;
        }
        let level = draft.unwrap_or(unit.level);
        sheet.level = level + 1;
        sheet.health = figure
            .borg
            .unit()
            .profile()
            .borg
            .health_at(&unit.colour, level as i32)
            .context("Story health")? as usize;
        ui.begin();
        sheet.draw(&mut figure, ui)?;
        if editing {
            ui.rect([0., 495., 960., 49.], [35, 42, 71, 255]);
            ui.menu_word(23., 519., &format!("Left/Right   Story level   {}", level + 1));
            ui.prompt(339., 519., SQUARE, "Earned");
            ui.prompt(559., 519., CROSS, "Apply");
            ui.prompt(768., 519., CIRCLE, "Cancel");
            #[cfg(all(feature = "preview", not(target_os = "vita")))]
            if preview_capture() {
                screenshot(ui, "borg-editor.ppm")?;
            }
        } else if editor || draft.is_some() {
            ui.rect([0., 495., 960., 49.], [128, 128, 128, 255]);
            ui.menu_word(
                25.,
                519.,
                if draft.is_some() {
                    "E   Story level"
                } else {
                    "Earned level"
                },
            );
            if editor {
                ui.prompt(230., 519., SELECT, "Edit");
            }
            ui.prompt(420., 519., CROSS, "Pose");
            ui.prompt(604., 519., SQUARE, "Reset");
            ui.prompt(780., 519., CIRCLE, "Back");
        }
        ui.finish();
    }
}

pub(super) fn show(
    game: &Game,
    e: &Entry,
    pad: &mut Pad,
    ui: &mut Ui,
    audio: &mut Audio<'_>,
    preview: &mut Preview,
    font: &TextFile,
) -> Result<bool> {
    let mut sheet: Option<Sheet> = None;
    loop {
        pad.read();
        if pad.pressed & QUIT != 0 {
            return Ok(false);
        }
        if pad.pressed & CIRCLE != 0 {
            audio.sound(123);
            if let Some(figure) = preview.poll(e.roster) {
                if let Some(sheet) = &mut sheet {
                    Fade::Black(16).leave(ui, |ui, _| sheet.draw(figure, ui))?;
                }
                figure.borg.play("idle")?;
            }
            return Ok(true);
        }
        if let Some(figure) = preview.poll(e.roster) {
            if sheet.is_none() {
                figure.borg.play("idle")?;
                let mut data = Sheet::new(game, e, &figure.borg.unit().profile().borg, font)?;
                Fade::Black(16).enter(ui, |ui, _| data.draw(figure, ui))?;
                sheet = Some(data);
            }
            let sheet = sheet.as_mut().unwrap();
            sheet.input(pad, figure, audio)?;
            ui.begin();
            sheet.draw(figure, ui)?;
            ui.finish();
        } else {
            ensure!(!preview.failed, "Could not load {}", e.name);
            // Circle can still cancel before the first pose.
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }
}

#[cfg(all(feature = "preview", not(target_os = "vita")))]
pub(super) fn capture(
    game: &Game,
    e: &Entry,
    ui: &mut Ui,
    preview: &mut Preview,
    audio: &mut Audio<'_>,
    font: &TextFile,
) -> Result<()> {
    for _ in 0..900 {
        if preview.poll(e.roster).is_some() {
            break;
        }
        ui.begin();
        ui.finish();
    }
    let figure = preview.poll(e.roster).context("Collection model")?;
    let mut sheet = Sheet::new(game, e, &figure.borg.unit().profile().borg, font)?;
    ensure!(sheet.pages.contains(&Page::Attacks) == e.owned, "Attack unlock");
    for (tick, b) in [(16, 0), (30, RIGHT), (46, RIGHT), (64, CROSS), (88, SQUARE)] {
        let pad = Pad {
            pressed: b,
            look: if b == CROSS { [255, 40] } else { [128; 2] },
            ..Default::default()
        };
        sheet.input(&pad, figure, audio)?;
        while sheet.tick < tick {
            ui.begin();
            sheet.draw(figure, ui)?;
            if sheet.tick == tick {
                screenshot(ui, &format!("sheet-{}-{tick}.ppm", e.number))?;
            }
            ui.finish();
        }
    }
    let mut pad = Pad {
        script: Some([0, RIGHT, 0, CROSS, 0, SQUARE, 0, CIRCLE].into()),
        ..Default::default()
    };
    ensure!(show(game, e, &mut pad, ui, audio, preview, font)?, "Sheet return");
    Ok(())
}
