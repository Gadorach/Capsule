//! Force choice, between the battle setup and the VS screen.
//! Browsing is read-only until the player accepts or opens the garage.
use super::*;
use crate::campaign::Stock;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::app::menu) enum Next {
    Back,
    Fight(Option<usize>),
    Quit,
}

#[derive(Clone, Copy)]
pub(in crate::app::menu) enum Alternative {
    Single(usize),
    Random,
}

struct Selection {
    forces: Vec<usize>,
    cursor: usize,
    alternative: bool,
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
        Self {
            forces,
            cursor,
            alternative: false,
        }
    }
    fn count(&self) -> usize {
        self.forces.len() + usize::from(self.alternative)
    }
    fn current(&self) -> Option<usize> {
        self.forces.get(self.cursor).copied()
    }
    fn move_by(&mut self, b: u32) -> bool {
        let step = i32::from(b & (RIGHT | R) != 0) - i32::from(b & (LEFT | L) != 0);
        if self.count() < 2 || step == 0 {
            return false;
        }
        self.cursor = wrap(self.cursor, step, self.count());
        true
    }
}

impl Session {
    pub(in crate::app::menu) fn choose_for_match(
        &mut self,
        game: &Game,
        pad: &mut Pad,
        ui: &mut Ui,
        audio: &mut Audio<'_>,
        initial: Option<usize>,
        alternative: Alternative,
        limit: u32,
    ) -> Result<Next> {
        select(
            game,
            pad,
            ui,
            audio,
            &mut self.campaign,
            &mut self.store,
            limit,
            initial,
            Some(alternative),
        )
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
    let active = s.stock.active;
    select(game, pad, ui, audio, s, store, limit, Some(active), None)
}

fn select(
    game: &Game,
    pad: &mut Pad,
    ui: &mut Ui,
    audio: &mut Audio<'_>,
    s: &mut Campaign,
    store: &mut Store,
    limit: u32,
    mut initial: Option<usize>,
    alternative: Option<Alternative>,
) -> Result<Next> {
    let mut pictures = None;
    loop {
        let mut selection = Selection::new(&s.stock);
        selection.alternative = alternative.is_some();
        if selection.alternative {
            selection.cursor = initial
                .and_then(|i| selection.forces.iter().position(|&n| n == i))
                .unwrap_or(selection.forces.len());
        }
        let panel = Panel::load(game, &s.stock, alternative, ui, pictures)?;
        audio.music(&game.library, 24, 1.);
        let mut repeat = Repeat::default();
        // Finish the authored entrance even if the button that opened
        // the selector is still down. The four ready ticks follow it.
        let mut frame = 60u32;
        for tick in 1..=frame {
            ui.begin();
            panel.draw(ui, &s.stock, &selection, limit, tick, None);
            ui.finish();
        }
        let mut chosen = None;
        let mut question_age = 0;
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
                    blackout(ui);
                    return Ok(Next::Fight(selection.current()));
                }
            } else if frame > 64 {
                if selection.move_by(b) {
                    audio.sound(119);
                }
                if b & CIRCLE != 0 {
                    audio.sound(123);
                    panel.leave(game, ui, &s.stock, &selection, limit, frame, None)?;
                    return Ok(Next::Back);
                }
                if b & TRIANGLE != 0 {
                    audio.sound(122);
                    panel.leave(
                        game,
                        ui,
                        &s.stock,
                        &selection,
                        limit,
                        frame,
                        Some(Destination::Editor),
                    )?;
                    break;
                }
                if b & (CROSS | START) != 0 {
                    let valid = selection
                        .current()
                        .map_or(selection.alternative, |n| !s.stock.paid_at(n, limit).is_empty());
                    if valid {
                        let opened = frame;
                        match panel.confirm(pad, ui, audio, &s.stock, &selection, limit, &mut frame) {
                            None => return Ok(Next::Quit),
                            Some(false) => {
                                repeat = Repeat::default();
                                continue;
                            }
                            Some(true) => question_age = frame - opened,
                        }
                        if alternative.is_none()
                            && let Some(i) = selection.current()
                        {
                            s.stock.active = i;
                        }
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
            if let Some(start) = chosen
                && frame - start < 24
            {
                // menu_question.rhai blinks the accepted answer for 24
                // ticks. Use the existing hold before the stage fade.
                panel
                    .question
                    .draw(ui, question_age + frame - start, true, frame / 4 % 2 == 1);
            }
            ui.finish();
        }
        let icons = panel.into_icons();
        let active = s.stock.active;
        s.stock.active = selection.current().unwrap_or(active);
        let edited = garage::from_selector(game, pad, ui, audio, s, limit, icons);
        initial = Some(s.stock.active);
        if alternative.is_some() {
            s.stock.active = active;
        }
        pictures = edited?;
        if pictures.is_none() {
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

pub(in crate::app::menu) struct Panel {
    art: Pieces,
    buttons: screen::SelectorButtons,
    back: Option<screen::Backdrop>,
    icons: Pieces,
    names: std::collections::BTreeMap<usize, (crate::render::letters::Letters, f32)>,
    layout: Layout,
    alternative: Option<(String, Option<usize>, u32)>,
    question: Question,
}

#[derive(Deserialize)]
struct QuestionPart {
    piece: usize,
    place: [f32; 3],
}
struct Question {
    parts: [QuestionPart; 6],
    art: Pieces,
}
impl Question {
    fn load(game: &Game) -> Result<Self> {
        let rows = &game.table("menu_question")?.rows;
        let parts: [QuestionPart; 6] = rows
            .iter()
            .cloned()
            .map(|r| r.try_into())
            .collect::<Result<Vec<_>, _>>()?
            .try_into()
            .ok()
            .context("Question layout")?;
        // The fourth part asks about leaving a menu. Keep the original
        // animated plate, cursor and regional Yes/No artwork around our prompt.
        let ids = parts
            .iter()
            .enumerate()
            .filter_map(|(i, p)| (i != 3).then_some(p.piece))
            .collect();
        let scene = screen::selected_scene(&game.library, "vsel00_mdl.arc", &ids)?;
        let mut art = Pieces::sampled(
            scene,
            |i| {
                if i == parts[0].piece {
                    43
                } else if i == parts[4].piece || i == parts[5].piece {
                    3
                } else {
                    usize::from(ids.contains(&i))
                }
            },
            |i, frame| {
                if i == parts[0].piece {
                    [frame as f32, 0., 0.]
                } else {
                    [0., frame as f32, 0.]
                }
            },
        );
        art.upload();
        Ok(Self { parts, art })
    }
    fn draw(&self, ui: &mut Ui, age: u32, yes: bool, lit: bool) {
        ui.veil([0, 0, 0, (110 * age.min(12) / 12) as u8]);
        let scale = (age.saturating_sub(7) as f32 * 0.15).min(1.);
        for i in [0, 2, 1, 4, 5] {
            let p = &self.parts[i];
            if i != 0 && scale == 0. {
                continue;
            }
            let [mut x, y, z] = p.place;
            if !yes && matches!(i, 1 | 2) {
                x += 55.8114;
            }
            let frame = if i == 0 {
                age.min(42) as usize
            } else if i >= 4 && (i == 4) != yes {
                2
            } else if i >= 4 && lit {
                1
            } else {
                0
            };
            let angle = if i == 1 {
                -1.40625 * age.saturating_sub(14) as f32
            } else {
                0.
            };
            let place = at(x, y, z - 260.)
                * Affine3A::from_rotation_z(angle.to_radians())
                * size(1., if i == 0 { 1. } else { scale });
            self.art.draw(p.piece, frame, place, camera(), false);
        }
        if age >= 12 {
            ui.centred(480., 231., 29., "Start battle?", WHITE);
        }
    }
}
fn camera() -> Mat4 {
    opengl::perspective(41f32.to_radians(), ASPECT, 1., 3000.)
}
fn size(x: f32, y: f32) -> Affine3A {
    Affine3A::from_scale(Vec3::new(x, y, 1.))
}
impl Panel {
    pub(in crate::app::menu) fn for_versus(game: &Game, stock: &Stock, ui: &mut Ui) -> Result<Self> {
        Self::load(game, stock, Some(Alternative::Random), ui, None)
    }
    pub(in crate::app::menu) fn quarter(
        &self,
        game: &Game,
        setup: &crate::game::versus::Setup,
        force: Option<usize>,
        paid: usize,
        cpu: bool,
    ) {
        if let Some(f) = force.map(|i| &setup.forces[i]) {
            self.disk(
                f.units
                    .iter()
                    .map(|&i| game.index.icons.get(&setup.owned[i].borg).copied()),
                paid,
                -484.197,
            );
            self.signs(
                f.number,
                f.units
                    .iter()
                    .map(|&i| setup.owned[i].price(usize::from(cpu)))
                    .sum(),
                true,
            );
        } else {
            self.disk(std::iter::empty(), 0, -484.197);
            self.signs(0, 0, true);
        }
    }
    pub(in crate::app::menu) fn into_icons(self) -> Pieces {
        self.icons
    }
    pub(in crate::app::menu) fn ask(&self, ui: &mut Ui, age: u32, yes: bool, lit: bool) {
        self.question.draw(ui, age, yes, lit);
    }
    pub(in crate::app::menu) const LAST: usize = 145;
    const BACK: usize = 98;
    const PERIOD: usize = 120;

    pub(in crate::app::menu) fn frames(i: usize) -> usize {
        match i {
            6 | 7 | 9 | 24 | 38 | 54 | 82 | 83 | 87 | 107..=110 | 145 => 1,
            8 | 39 => 10,
            Self::BACK => 1,
            _ => 0,
        }
    }

    fn confirm(
        &self,
        pad: &mut Pad,
        ui: &mut Ui,
        audio: &mut Audio<'_>,
        stock: &Stock,
        selection: &Selection,
        limit: u32,
        frame: &mut u32,
    ) -> Option<bool> {
        let mut yes = true;
        let mut stick_ready = (60..=196).contains(&pad.axes[0]);
        audio.sound(122);
        for age in 1u32.. {
            *frame = frame.saturating_add(1);
            ui.begin();
            self.draw(ui, stock, selection, limit, *frame, None);
            self.question.draw(ui, age, yes, false);
            #[cfg(all(feature = "preview", not(target_os = "vita")))]
            if age == 16 && preview_capture() {
                let _ = screenshot(ui, "force-confirm.ppm");
            }
            ui.finish();
            pad.read();
            if pad.pressed & QUIT != 0 {
                return None;
            }
            let neutral = (60..=196).contains(&pad.axes[0]);
            if pad.pressed & (LEFT | RIGHT | UP | DOWN) != 0 || stick_ready && !neutral {
                yes = !yes;
                audio.sound(119);
            }
            stick_ready = neutral;
            let cancel = pad.pressed & CIRCLE != 0;
            if cancel || age >= 10 && pad.pressed & (CROSS | START) != 0 {
                if yes && !cancel {
                    return Some(true);
                }
                audio.sound(123);
                for closing in (0..age.min(14)).rev() {
                    *frame = frame.saturating_add(1);
                    ui.begin();
                    self.draw(ui, stock, selection, limit, *frame, None);
                    self.question.draw(ui, closing, yes, false);
                    ui.finish();
                }
                return Some(false);
            }
        }
        None
    }
    pub(super) fn load(
        game: &Game,
        stock: &Stock,
        alternative: Option<Alternative>,
        ui: &mut Ui,
        previous: Option<Pieces>,
    ) -> Result<Self> {
        let mut needed: std::collections::BTreeSet<_> = stock
            .forces
            .iter()
            .flat_map(|f| &f.slots)
            .filter_map(|&i| stock.units[i].icon)
            .collect();
        let alternative = match alternative {
            Some(Alternative::Single(i)) => {
                let id = &game.roster[i];
                let icon = game.index.icons.get(id).copied();
                needed.extend(icon);
                let name = &game.index.entries[id].name;
                Some((name.clone(), icon, game.index.normal_cost(id)?))
            }
            Some(Alternative::Random) => Some(("Random force".to_owned(), None, 0)),
            None => None,
        };
        let ((art, back, names), icons) =
            with_miniatures(game, Destination::Selector.name(), needed, previous, || {
                let file = Destination::Selector.load(game, ui)?;
                let back = screen::Backdrop::prepare(&file, Self::BACK, Self::PERIOD);
                let frames = |i| {
                    if i == Self::BACK && back.is_none() {
                        Self::PERIOD
                    } else {
                        Self::frames(i)
                    }
                };
                let mut art = Pieces::sampled(file, frames, |id, n| {
                    if id == Self::BACK {
                        [n as f32, 3., n as f32]
                    } else {
                        [n as f32; 3]
                    }
                });
                art.upload();
                let mut names = std::collections::BTreeMap::new();
                let mut forces = stock
                    .forces
                    .iter()
                    .enumerate()
                    .filter(|(_, f)| !f.slots.is_empty() && !f.name.is_empty())
                    .peekable();
                if forces.peek().is_some() || alternative.is_some() {
                    let font = collection::text_file(game, "msg00.mdt")?;
                    let label = |name: &str| {
                        let width =
                            crate::render::letters::width(&font.write(name), game.library.letter_width);
                        (
                            collection::letters(game, &font, name, FORCE_NAME_INK),
                            (10. / width.max(10.)),
                        )
                    };
                    for (i, force) in forces {
                        names.insert(i + 1, label(&force.name));
                    }
                    if let Some((name, _, _)) = &alternative {
                        names.insert(0, label(name));
                    }
                }
                Ok((art, back, names))
            })?;
        Ok(Self {
            art,
            buttons: screen::SelectorButtons::new(),
            back,
            icons,
            names,
            layout: Layout::load()?,
            alternative,
            question: Question::load(game)?,
        })
    }
    fn disk(
        &self,
        slots: impl DoubleEndedIterator<Item = Option<usize>> + ExactSizeIterator,
        paid: usize,
        z: f32,
    ) {
        let count = slots.len();
        let (id, angle) = match count {
            0 => (145, 0.),
            1..=15 => (107, 29.99817f32),
            16..=23 => (108, 39.99573),
            _ => (109, 49.99878),
        };
        let lean = angle.to_radians();
        let tilt = Affine3A::from_rotation_x(lean);
        let base = at(0., -7.5026, z) * tilt;
        // The fasteners on the underside must be hidden by the plate.
        self.art.draw(id, 0, base, camera(), true);
        // Back row first. Stands follow the slope but the pictures stand upright.
        for (i, icon) in slots.enumerate().rev() {
            let Spot { x, z, size: k, shade } = self.layout.spot(count, i);
            let colour = if i < paid {
                [shade, shade, shade, 1.]
            } else {
                [0., 0., 0., 0.25]
            };
            let stand = base * at(x, 0.5, z) * size(k, k);
            if i < paid {
                self.art.shade(110, stand, camera());
            } else {
                self.art.paint(110, 0, stand, camera(), false, colour);
            }
            if let Some(icon) = icon {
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
    fn signs(&self, number: usize, cost: u32, quarter: bool) {
        let label = if quarter {
            at(-71.0409, -94.557, -410.)
        } else {
            at(-71.0409, -114.557, -480.)
        };
        self.art.draw(9, 0, label, camera(), false);
        if number != 0 {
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
        }
        if let Some((text, fit)) = self.names.get(&number) {
            // Upright text is positioned by the centre of its first glyph.
            let start = label.transform_point3(Vec3::new(10.2041, 8.0145, 0.5));
            let p = camera().project_point3(start);
            let unit = 272. / (-start.z * 20.5f32.to_radians().tan()) * fit;
            let half = 12. * 1.4 * unit;
            text.draw(
                usize::MAX,
                [480. * (1. + p.x) - half, 272. * (1. - p.y) - half],
                1.4 * unit,
                25.5 * unit,
            );
        }
        let (y, depth) = if quarter {
            (-82.6335, 409.)
        } else {
            (-108.633, 479.)
        };
        let left = (ASPECT - 4. / 3.) * depth * 20.5f32.to_radians().tan();
        let price = at(-136.994 - left, y, -depth) * Affine3A::from_rotation_z(13.99658f32.to_radians());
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
    fn hints(&self, frame: u32) {
        // The disc supplies the purple discs and regional words. Use
        // the battle HUD's Vita caps for Back, Confirm and Force Edit.
        let press = if frame / 16 % 2 == 0 { 1. } else { 0.91 };
        for (index, (x, word)) in [(-74.7878, 83), (-8.171, 82), (58.4458, 87)]
            .into_iter()
            .enumerate()
        {
            let x = x * (ASPECT / (4. / 3.));
            let base = at(x, -96.8047, -297.);
            let button_at = base * size(0.4, 0.4);
            self.art.draw(54, 0, button_at, camera(), false);
            self.buttons.draw(index, base * size(press, press), camera());
            self.art.draw(
                word,
                0,
                base * at(7.4215, 0., 0.) * size(0.5, 0.5),
                camera(),
                false,
            );
        }
    }

    fn leave(
        &self,
        game: &Game,
        ui: &mut Ui,
        stock: &Stock,
        selection: &Selection,
        limit: u32,
        frame: u32,
        next: Option<Destination>,
    ) -> Result<()> {
        Fade::Black(30).towards(ui, game, next, |ui, step| {
            self.draw(ui, stock, selection, limit, frame + step, None);
            Ok(())
        })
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
        let projection = opengl::perspective(41f32.to_radians(), 4. / 3., 1., 3000.);
        if let Some(back) = &self.back {
            back.draw(&self.art, frame, projection);
        } else {
            self.art.draw(
                Self::BACK,
                frame as usize % Self::PERIOD,
                self.art.place(Self::BACK),
                projection,
                false,
            );
        }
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
        let slots = active.map_or(&[][..], |i| stock.forces[i].slots.as_slice());
        let paid = active.map_or(0, |i| stock.paid_at(i, limit).len());
        let cost = slots.iter().map(|&i| stock.units[i].cost).sum();
        let extra = self.alternative.as_ref().filter(|_| active.is_none());
        if let Some((_, icon, price)) = extra {
            self.disk(icon.iter().copied().map(Some), 1, -554.197);
            self.signs(0, *price, false);
        } else {
            self.disk(slots.iter().map(|&i| stock.units[i].icon), paid, -554.197);
            self.signs(active.map_or(0, |i| i + 1), cost, false);
        }
        if selection.count() > 1
            && frame >= 65
            && chosen.map_or((frame - 65) / 32 % 2 == 0, |t| (frame - t) / 2 % 2 == 0)
        {
            self.art.draw(6, 0, at(0., -13.5934, -330.), camera(), false);
        }
        self.hints(frame);
        let dark = chosen.map_or(60u32.saturating_sub(frame), |at| {
            (frame - at).saturating_sub(32).min(60)
        });
        if dark != 0 {
            ui.veil([0, 0, 0, (dark * 255 / 60) as u8]);
        }
    }
}

#[cfg(any(vita_debugger, feature = "preview"))]
pub(in crate::app::menu) fn sample_full_box(
    game: &Game,
    stock: &Stock,
    pad: &mut Pad,
    ui: &mut Ui,
) -> Result<Option<Pieces>> {
    let start = micros();
    let panel = Panel::load(game, stock, Some(Alternative::Single(0)), ui, None)?;
    let mut selection = Selection::new(stock);
    let loaded = micros();
    for frame in 1..=120 {
        pad.read();
        if pad.pressed & (START | QUIT) != 0 {
            return Ok(None);
        }
        if frame > 64 && frame % 10 == 0 {
            selection.move_by(RIGHT);
        }
        ui.begin();
        panel.draw(ui, stock, &selection, 2000, frame, None);
        #[cfg(all(feature = "preview", not(target_os = "vita")))]
        if matches!(frame, 1 | 30 | 60 | 66 | 96 | 120) {
            screenshot(ui, &format!("full-selector-{frame}.ppm"))?;
        }
        ui.finish();
    }
    checkpoint!(
        "Full selector: load_us={} frames=120 elapsed_us={}",
        loaded - start,
        micros() - loaded
    );
    panel.leave(game, ui, stock, &selection, 2000, 120, Some(Destination::Editor))?;
    Ok(Some(panel.icons))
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
    let panel = Panel::load(game, &stock, None, ui, None)?;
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
pub(in crate::app::menu) fn capture_motion(game: &Game, ui: &mut Ui) -> Result<()> {
    let mut stock = Campaign::new(game, 4)?.stock;
    stock.forces[0].slots = vec![1, 2, 0];
    let panel = Panel::load(game, &stock, None, ui, None)?;
    let selection = Selection::new(&stock);
    for tick in 0..=Panel::PERIOD {
        ui.begin();
        panel.draw(ui, &stock, &selection, 2000, 120 + tick as u32, None);
        screenshot(ui, &format!("selector-{tick:03}.ppm"))?;
        ui.finish();
    }
    Ok(())
}

#[cfg(all(feature = "preview", not(target_os = "vita")))]
pub(in crate::app::menu) fn exercise_match(game: &Game, ui: &mut Ui, audio: &mut Audio<'_>) -> Result<()> {
    ensure!(crate::campaign::save_root().is_none(), "Use an in-memory player");
    let mut s = Session::open(game)?;
    s.campaign.stock.forces[19].slots = vec![1];
    let mut pad = Pad::default();
    // From the selected single borg go left to Force 20, edit its
    // roster, decline once, then confirm the updated force.
    pad.script = Some(
        [
            START, 0, LEFT, 0, TRIANGLE, 0, RIGHT, 0, RIGHT, 0, CROSS, 0, CROSS, 0, CIRCLE, 0, START, 0,
            CROSS,
        ]
        .into_iter()
        .chain([0; 14])
        .chain([RIGHT, 0, CROSS, 0, CROSS])
        .chain([0; 18])
        .chain([CROSS])
        .chain([0; 92])
        .collect(),
    );
    let result = s.choose_for_match(game, &mut pad, ui, audio, None, Alternative::Single(0), 2000)?;
    ensure!(
        result == Next::Fight(Some(19))
            && s.campaign.stock.active == 0
            && s.campaign.stock.forces[19].slots == [1, 2]
            && pad.script.as_ref().unwrap().is_empty(),
        "Match selector handoff: {result:?}"
    );
    pad.script = Some([START, 0, CROSS, 0, CIRCLE, 0, CIRCLE].into());
    ensure!(
        s.choose_for_match(game, &mut pad, ui, audio, None, Alternative::Random, 2000)? == Next::Back,
        "Confirmation cancellation"
    );
    checkpoint!(
        "Match selector: edited Force 20, declined and accepted, kept Story force and cancelled random"
    );
    exercise(game, ui, audio)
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
        .chain([0; 16])
        .chain([CROSS])
        .chain([0; 93])
        .collect(),
    );
    ensure!(
        choose(game, &mut pad, ui, audio, &mut s, &mut store, limit)? == Next::Fight(Some(19))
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
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn force_selector_keeps_the_disc_stands_and_motion() -> Result<()> {
        let disc = std::env::var_os("CAPSULE_DISC").context("disc")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("cache")?;
        let (lib, _) = crate::cache::load(crate::paths(disc.into(), "../../content"), Path::new(&cache))?;
        let full = screen::scene(&lib, "vsel01_mdl.arc")?;
        let selected = screen::menu_scene(&lib, "vsel01_mdl.arc", Panel::LAST, Panel::frames)?;
        assert_eq!(full.pieces.len(), selected.pieces.len());
        assert!(selected.model.byte_count() < full.model.byte_count() / 2);
        for id in 0..full.pieces.len() {
            let meshes = |scene: &capsule_model::scene::SceneFile| {
                scene.model.meshes.iter().filter(|m| m.part == id).count()
            };
            if Panel::frames(id) == 0 {
                assert_eq!(meshes(&selected), 0);
            } else {
                assert_eq!(meshes(&selected), meshes(&full), "piece {id}");
                let (a, b) = (&selected.pieces[id], &full.pieces[id]);
                assert_eq!(a.first_joint, b.first_joint);
                assert_eq!(a.skeleton, b.skeleton);
                assert_eq!(a.animations.len(), b.animations.len());
                for (a, b) in a.animations.iter().zip(&b.animations) {
                    assert_eq!(a.joints, b.joints);
                    assert_eq!(a.length, b.length);
                }
            }
        }
        Ok(())
    }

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
