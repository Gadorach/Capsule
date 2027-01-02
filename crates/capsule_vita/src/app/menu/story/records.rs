//! The two campaign record pages and the last picture, from story03.
use super::*;
use std::collections::BTreeMap;

#[derive(Deserialize)]
struct Part {
    piece: usize,
    place: [f32; 3],
    side: Option<f32>,
}
#[derive(Deserialize)]
struct Number {
    tells: String,
    digits: u32,
    place: Option<[f32; 2]>,
    side: Option<f32>,
}
#[derive(Deserialize)]
struct Row {
    pieces: Vec<Part>,
    numbers: Vec<Number>,
}
#[derive(Deserialize)]
struct Sums {
    rows: Vec<Row>,
    places: BTreeMap<String, [f32; 2]>,
    far: f32,
    step: u32,
    gap: f32,
    depth: f32,
}
#[derive(Deserialize)]
struct List {
    pieces: Vec<Part>,
    numbers: Vec<Number>,
    name: Part,
    far: f32,
    shown: usize,
    height: f32,
    leap: f32,
    scroll: u32,
    gap: f32,
    size: f32,
    depth: f32,
    picture: Picture,
    arrow: Arrow,
    waits: Waits,
}
#[derive(Deserialize)]
struct Picture {
    piece: usize,
    place: [f32; 3],
    shadow: [f32; 3],
    darkness: f32,
}
#[derive(Deserialize)]
struct Arrow {
    piece: usize,
    up: [f32; 3],
    down: [f32; 3],
    beat: u32,
    shown: u32,
}
#[derive(Deserialize)]
struct Waits {
    rows: u32,
    rows_back: u32,
    picture: u32,
}
#[derive(Deserialize)]
struct Layout {
    sums: Sums,
    list: List,
    slide: u32,
    digit: usize,
    field_of_view: f32,
    music: u32,
    fade: u32,
    favourite: usize,
    minute: u64,
    backdrop: Backdrop,
    end: End,
}
#[derive(Deserialize)]
struct Backdrop {
    pieces: Vec<Part>,
    button: Button,
}
#[derive(Deserialize)]
struct Button {
    pieces: [usize; 2],
    place: [f32; 3],
    ticks: u32,
}
#[derive(Deserialize)]
struct Clouds {
    back: Part,
    cloud: usize,
    places: Vec<[f32; 3]>,
    wind: f32,
    left: f32,
    right: f32,
}
#[derive(Deserialize)]
struct End {
    backdrop: Part,
    door: Door,
    words: Words,
    ticks: Times,
    silence: u32,
}
#[derive(Deserialize)]
struct Door {
    piece: usize,
    place: [f32; 3],
    open: u32,
    closed: u32,
}
#[derive(Deserialize)]
struct Words {
    piece: usize,
    place: [f32; 3],
    ticks: u32,
}
#[derive(Deserialize)]
struct Times {
    wait: u32,
    words: u32,
    opening: u32,
    stay: u32,
    rest: u32,
}

fn layout() -> Result<Layout> {
    let settings: toml::Table = toml::from_str(include_str!(
        "../../../../../../content/definitions/screens/campaign_records.toml"
    ))?;
    Ok(settings["values"].clone().try_into()?)
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Page {
    FadeIn,
    Sums,
    ToList,
    List,
    ToSums,
    Waiting,
    Opening,
    Open,
    Closing,
    Closed,
    FadeOut,
}
use self::Page::*;

struct State {
    page: Page,
    tick: u32,
    age: u32,
    first: usize,
    way: i32,
    moved: u32,
    beat: u32,
    door: u32,
    grown: u32,
}
impl State {
    fn new() -> Self {
        Self {
            page: FadeIn,
            tick: 0,
            age: 0,
            first: 0,
            way: 0,
            moved: 0,
            beat: 0,
            door: 0,
            grown: 0,
        }
    }
    fn go(&mut self, page: Page) {
        self.page = page;
        self.tick = 0;
    }
    fn step(&mut self, l: &Layout, b: u32) -> Option<i64> {
        self.age = self.age.wrapping_add(1);
        self.tick += 1;
        let accept = b & (CROSS | START) != 0;
        let list = &l.list;
        let sums_time = l.slide + l.sums.rows.len() as u32 * l.sums.step;
        let end = &l.end;
        match self.page {
            FadeIn if self.tick >= l.fade => self.go(Sums),
            Sums if self.tick >= sums_time && accept => {
                self.go(ToList);
                return Some(122);
            }
            ToList if self.tick >= sums_time => {
                self.first = 0;
                self.beat = 0;
                self.go(List)
            }
            List if self.tick >= l.slide + list.waits.rows => {
                if self.way != 0 {
                    self.moved += 1;
                    if self.moved <= list.scroll {
                        return None;
                    }
                    if self.way > 0 {
                        self.first += 1;
                    }
                    self.way = 0;
                }
                if accept {
                    self.go(Waiting);
                    return Some(122);
                }
                if b & CIRCLE != 0 {
                    self.go(ToSums);
                    return Some(123);
                }
                self.beat = (self.beat + 1) % list.arrow.beat;
                if b & DOWN != 0 && self.first + list.shown < 13 {
                    self.way = 1;
                } else if b & UP != 0 && self.first > 0 {
                    self.first -= 1;
                    self.way = -1;
                }
                if self.way != 0 {
                    self.moved = 0;
                    self.beat = 0;
                    return Some(119);
                }
            }
            ToSums if self.tick >= l.slide + list.waits.rows_back => self.go(Sums),
            Waiting if accept || self.tick >= end.ticks.wait => self.go(Opening),
            Opening if self.tick >= end.ticks.opening => self.go(Open),
            Open if accept || self.tick >= end.ticks.stay => self.go(Closing),
            Closing if self.door >= end.door.closed => self.go(Closed),
            Closed if self.tick >= end.ticks.rest => self.go(FadeOut),
            _ => (),
        }
        if matches!(self.page, Opening | Open) {
            self.door = (self.door + 1).min(end.door.open);
            if self.page == Open || self.tick >= end.ticks.words {
                self.grown = (self.grown + 1).min(end.words.ticks);
            }
        } else if self.page == Closing {
            self.door = (self.door + 1).min(end.door.closed);
            self.grown = self.grown.saturating_sub(1);
        }
        None
    }
    fn offset(&self, wait: u32, slide: u32) -> f32 {
        let share = eased((self.tick + 1).saturating_sub(wait), slide);
        if matches!(self.page, ToList | ToSums) {
            share
        } else {
            1. - share
        }
    }
    fn rise(&self, list: &List, index: usize) -> f32 {
        let leap = if index == 0 || index == list.shown {
            list.leap
        } else {
            list.height
        };
        let below = if index == list.shown {
            list.height - list.leap
        } else {
            0.
        };
        let share = eased(self.moved, list.scroll);
        let rise = match self.way {
            1 => share,
            -1 => 1. - share,
            _ => 0.,
        };
        below + leap * rise - list.height * index as f32
    }
}

struct Screen {
    layout: Layout,
    clouds: Clouds,
    art: Pieces,
    partner: Pieces,
    door_motion: Vec<Affine3A>,
    camera: Mat4,
    edge: f32,
}
const SPREAD: f32 = ASPECT / (4. / 3.);
pub(super) fn show(
    game: &Game,
    s: &Campaign,
    pad: &mut Pad,
    ui: &mut Ui,
    audio: &mut Audio<'_>,
) -> Result<Action> {
    let screen = Screen::load(game, s)?;
    let l = &screen.layout;
    let mut state = State::new();
    let mut repeat = Repeat::default();
    audio.music(&game.library, l.music, 1.);
    loop {
        pad.read();
        if pad.pressed & QUIT != 0 {
            return Ok(Action::Quit);
        }
        if let Some(n) = state.step(l, pad.pressed | repeat.read(pad)) {
            audio.sound(n);
        }
        if state.page == Closed && state.tick == 0 {
            audio.fade_ticks(l.end.silence);
        }
        ui.begin();
        screen.draw(s, &state, ui);
        #[cfg(all(feature = "preview", not(target_os = "vita")))]
        if std::env::var("CAPSULE_CAPTURE").as_deref() == Ok("records") {
            let name = match (state.page, state.tick) {
                (Sums, 32) => Some("arriving"),
                (Sums, 61) => Some("totals"),
                (List, 44) => Some("first"),
                (List, _) if state.moved == 8 && state.way != 0 => Some("scroll"),
                (List, _) if state.first == 8 && state.way == 0 => Some("last"),
                (Waiting, 1) => Some("picture"),
                (Opening, 15) => Some("opening"),
                (Open, 1) => Some("open"),
                (Closed, 1) => Some("closed"),
                _ => None,
            };
            if let Some(name) = name {
                screenshot(ui, &format!("records-{name}.ppm"))?;
            }
        }
        ui.finish();
        if state.page == FadeOut && state.tick >= l.fade {
            return Ok(Action::Opening);
        }
    }
}

#[cfg(all(feature = "preview", not(target_os = "vita")))]
pub(in crate::app::menu) fn exercise(game: &Game, ui: &mut Ui, audio: &mut Audio<'_>) -> Result<()> {
    let mut story = Campaign::new(game, 41)?;
    story.battles = 164;
    story.losses = 14;
    story.records.borgs = 125;
    story.records.parts = 92;
    story.records.ticks = (12 * 60 + 34) * 3600;
    for (i, c) in story.records.commanders.iter_mut().enumerate() {
        c.won = i as u32 + 1;
        c.lost = i as u32 % 4;
        c.beside = if i == 1 { 57 } else { i as u32 };
    }
    let mut buttons = std::collections::VecDeque::new();
    let mut press = |wait: usize, button| {
        buttons.extend(std::iter::repeat_n(0, wait));
        buttons.push_back(button);
    };
    press(100, CROSS);
    press(111, CIRCLE);
    press(110, START);
    press(110, DOWN);
    for _ in 1..8 {
        press(17, DOWN);
    }
    press(18, UP);
    press(18, CROSS);
    press(4, START);
    press(75, CROSS);
    press(85, 0);
    let mut pad = Pad {
        script: Some(buttons),
        ..Default::default()
    };
    ensure!(
        matches!(show(game, &story, &mut pad, ui, audio)?, Action::Opening),
        "Records return"
    );
    checkpoint!("Story records: totals, list, back, scroll, final picture and opening handoff passed");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn list_limits_and_automatic_finish() -> Result<()> {
        let l = layout()?;
        let mut s = State::new();
        for _ in 0..100 {
            s.step(&l, 0);
        }
        assert_eq!(s.page, Sums);
        s.step(&l, CROSS);
        for _ in 0..120 {
            s.step(&l, 0);
        }
        assert_eq!(s.page, List);
        for (button, expected) in [(DOWN, 8), (UP, 0)] {
            for _ in 0..200 {
                s.step(&l, button);
            }
            assert_eq!(s.first, expected);
            assert_eq!(s.way, 0);
        }
        s.step(&l, START);
        assert_eq!(s.page, Waiting);
        let mut saw_words = false;
        for _ in 0..1400 {
            s.step(&l, 0);
            saw_words |= s.grown == l.end.words.ticks;
            if s.page == FadeOut {
                break;
            }
        }
        assert!(saw_words);
        assert_eq!((s.page, s.door, s.grown), (FadeOut, l.end.door.closed, 0));
        Ok(())
    }
}
fn place(p: [f32; 3]) -> Affine3A {
    Affine3A::from_translation(Vec3::from_array(p))
}
fn stretch() -> Affine3A {
    Affine3A::from_scale(Vec3::new(SPREAD, 1., 1.))
}

impl Screen {
    fn load(game: &Game, s: &Campaign) -> Result<Self> {
        let l = layout()?;
        let clouds = toml::from_str(include_str!(
            "../../../../../../content/definitions/tables/story_clouds.toml"
        ))?;
        let companion = s.records.companion(l.favourite);
        let partner = Pieces::new(
            screen::scene(&game.library, &format!("stc{companion:02x}_mdl.arz"))?,
            |id| usize::from(id == l.list.picture.piece),
        );
        let scene = screen::menu_scene(&game.library, "story03_mdl.arc", 43, |_| 1)?;
        ensure!(scene.pieces.len() > l.end.words.piece, "Incomplete records scene");
        // Pieces are baked relative to the root. Keep the aperture's animated
        // scale and rotation while replacing its translation with the layout.
        let door = &scene.pieces[l.end.door.piece];
        let door_motion = (0..=l.end.door.closed)
            .map(|frame| {
                door.pose(&capsule_model::scene::PieceMoment {
                    animation: door.animations.first().map(|a| (a, frame as f32)),
                    translation: Some(Vec3::from_array(l.end.door.place)),
                    ..Default::default()
                })
                .joints[0]
            })
            .collect();
        let art = Pieces::new(scene, |id| {
            if id == l.digit {
                10
            } else if id == l.end.door.piece {
                l.end.door.closed as usize + 1
            } else {
                1
            }
        });
        let fov = l.field_of_view.to_radians();
        Ok(Self {
            layout: l,
            clouds,
            art,
            partner,
            door_motion,
            camera: opengl::perspective(fov, ASPECT, 1., 15000.),
            edge: (ASPECT - 4. / 3.) * (fov / 2.).tan(),
        })
    }
    fn draw(&self, s: &Campaign, state: &State, ui: &mut Ui) {
        let l = &self.layout;
        let draw = |piece, base| self.art.draw(piece, 0, base, self.camera, false);
        if matches!(state.page, FadeIn | Sums | ToList | List | ToSums) {
            let clouds = &self.clouds;
            draw(clouds.back.piece, place(clouds.back.place) * stretch());
            for &[x, y, z] in &clouds.places {
                let x = clouds.left
                    + (x - clouds.left - state.age as f32 * clouds.wind / SPREAD)
                        .rem_euclid(clouds.right - clouds.left);
                draw(clouds.cloud, at(x * SPREAD, y, z));
            }
            for p in &l.backdrop.pieces {
                draw(p.piece, at(self.edge * p.place[2], 0., 0.) * place(p.place));
            }
            match state.page {
                Sums | ToList => self.sums(s, state),
                List | ToSums => self.list(s, state),
                _ => (),
            }
            let button = &l.backdrop.button;
            draw(
                button.pieces[(state.age / button.ticks % 2) as usize],
                at(-self.edge * button.place[2], 0., 0.) * place(button.place),
            );
        } else {
            let e = &l.end;
            draw(e.backdrop.piece, place(e.backdrop.place));
            if state.door > 0 {
                self.art.draw(
                    e.door.piece,
                    state.door as usize,
                    self.door_motion[state.door as usize],
                    self.camera,
                    false,
                );
            }
            if state.grown > 0 {
                draw(
                    e.words.piece,
                    place(e.words.place) * scale(state.grown as f32 / e.words.ticks as f32),
                );
            }
        }
        if matches!(state.page, FadeIn | FadeOut) {
            let t = if state.page == FadeIn {
                l.fade - state.tick
            } else {
                state.tick
            };
            ui.overlay([0, 0, 0, (t * 255 / l.fade) as u8]);
        }
    }
    fn digits(&self, number: &Number, value: u64, base: Affine3A, gap: f32, size: f32) {
        let mut value = value.min(10u64.pow(number.digits) - 1);
        for i in 0..number.digits {
            self.art.draw(
                self.layout.digit,
                (value % 10) as usize,
                base * at(-(i as f32) * gap, 0., 0.) * scale(size),
                self.camera,
                false,
            );
            value /= 10;
            if value == 0 {
                break;
            }
        }
    }
    fn sums(&self, s: &Campaign, state: &State) {
        let sum = &self.layout.sums;
        let minutes = s.records.ticks / self.layout.minute;
        let won = u64::from(s.battles - s.losses);
        for (index, row) in sum.rows.iter().enumerate() {
            let y = state.offset((index as u32 + 1) * sum.step, self.layout.slide)
                * sum.far
                * if state.page == Sums { -1. } else { 1. };
            for (i, part) in row.pieces.iter().enumerate() {
                let [x, py, z] = part.place;
                let base = if i == 0 {
                    at(x * SPREAD, py + y, z) * stretch()
                } else {
                    at(x - x.signum() * self.edge * z, py + y, z)
                };
                self.art.draw(part.piece, 0, base, self.camera, false);
            }
            for n in &row.numbers {
                let value = match n.tells.as_str() {
                    "battles" => s.battles.into(),
                    "won" => won,
                    "lost" => s.losses.into(),
                    "share" => won * 100 / u64::from(s.battles.max(1)),
                    "borgs" => s.records.borgs.into(),
                    "parts" => s.records.parts.into(),
                    "hours" => minutes / 60,
                    "minutes" => minutes % 60,
                    _ => continue,
                };
                let [x, py] = sum.places[&n.tells];
                self.digits(
                    n,
                    value,
                    at(x - self.edge * sum.depth, py + y, sum.depth),
                    sum.gap,
                    1.,
                );
            }
        }
    }
    fn list(&self, s: &Campaign, state: &State) {
        let l = &self.layout;
        let list = &l.list;
        let far = list.far * (2. * SPREAD - 1.);
        let p = &list.picture;
        let x = state.offset(list.waits.picture, l.slide) * far;
        let picture = |pos: [f32; 3]| at(x - self.edge * pos[2], 0., 0.) * place(pos);
        self.partner.paint(
            p.piece,
            0,
            picture(p.shadow),
            self.camera,
            false,
            [0., 0., 0., p.darkness],
        );
        self.partner
            .draw(p.piece, 0, picture(p.place), self.camera, false);
        let wait = if state.page == ToSums {
            list.waits.rows_back
        } else {
            list.waits.rows
        };
        let x = state.offset(wait, l.slide) * far;
        for i in 0..=list.shown {
            let index = state.first + i;
            let Some(c) = s.records.commanders.get(index) else {
                break;
            };
            let y = state.rise(list, i);
            let base = |side: f32, z: f32| at(x - self.edge * side * z, y, 0.);
            for p in &list.pieces {
                let pos = if let Some(side) = p.side {
                    base(side, p.place[2]) * place(p.place)
                } else {
                    at(x, y, 0.) * stretch() * place(p.place)
                };
                self.art.draw(p.piece, 0, pos, self.camera, false);
            }
            let name = &list.name;
            self.art.draw(
                name.piece + index,
                0,
                base(-1., name.place[2]) * place(name.place),
                self.camera,
                false,
            );
            for n in &list.numbers {
                let value = match n.tells.as_str() {
                    "won" => c.won,
                    "lost" => c.lost,
                    "beside" => c.beside,
                    _ => continue,
                };
                let [nx, ny] = n.place.unwrap();
                self.digits(
                    n,
                    value.into(),
                    base(n.side.unwrap(), list.depth) * at(nx, ny, list.depth),
                    list.gap,
                    list.size,
                );
            }
        }
        let a = &list.arrow;
        if state.page == List && state.tick >= wait + l.slide && state.beat < a.shown {
            if state.first > 0 {
                self.art.draw(a.piece, 0, place(a.up), self.camera, false);
            }
            if state.first + list.shown < 13 {
                self.art.draw(
                    a.piece,
                    0,
                    place(a.down) * Affine3A::from_rotation_z(std::f32::consts::PI),
                    self.camera,
                    false,
                );
            }
        }
    }
}
