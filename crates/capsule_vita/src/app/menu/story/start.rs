//! The Story and difficulty panels use the disc labels and the shared
//! choice-menu timing. Select keeps Mission Test independent of the save.
use super::*;
use crate::render::letters::Letters;
pub(in crate::app::menu) mod full;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Start {
    Continue,
    Begin(u32),
    Replay(u32),
    MissionTest,
    Back,
    Quit,
}
#[derive(Deserialize)]
struct Part {
    piece: usize,
    place: [f32; 3],
}
impl Part {
    fn at(&self) -> Affine3A {
        Affine3A::from_translation(self.place.into())
    }
}
#[derive(Deserialize)]
struct Panel {
    #[serde(flatten)]
    part: Part,
    opening: u32,
}
impl Panel {
    fn motion(&self, scene: &capsule_model::scene::SceneFile) -> Vec<Affine3A> {
        let piece = &scene.pieces[self.part.piece];
        (0..=self.opening)
            .map(|frame| {
                piece
                    .pose(&capsule_model::scene::PieceMoment {
                        animation: piece.animations.first().map(|a| (a, frame as f32)),
                        translation: Some(self.part.place.into()),
                        ..Default::default()
                    })
                    .joints[0]
            })
            .collect()
    }
}
#[derive(Deserialize)]
struct Gear {
    #[serde(flatten)]
    part: Part,
    turn: f32,
}
#[derive(Deserialize)]
struct Looks {
    chosen: usize,
    lit: usize,
    aside: usize,
}
#[derive(Deserialize)]
struct Settings {
    field_of_view: f32,
    rest: u32,
    appearing: u32,
    wait: u32,
    blink: u32,
    panel: Panel,
    bar: Part,
    gear: Gear,
    looks: Looks,
}
#[derive(Deserialize)]
struct Row {
    #[serde(flatten)]
    part: Part,
    cursor: f32,
}
#[derive(Deserialize)]
struct Choices {
    clears: u32,
    choices: Vec<Row>,
}
#[derive(Deserialize)]
struct Levels {
    count: u32,
    panel: Panel,
    number: Part,
    word: Part,
    up: Part,
    down: Part,
    beat: u32,
    shown: u32,
}
#[derive(Deserialize)]
struct Hints {
    #[serde(flatten)]
    part: Part,
    table: String,
    lines: [[f32; 2]; 2],
    colour: usize,
    advance: f32,
}
#[derive(Deserialize)]
struct Layout {
    fade: u32,
    hints: Hints,
    menus: Vec<Choices>,
    levels: Levels,
}
struct Board {
    art: Pieces,
    settings: Settings,
    layout: Layout,
    hints: Vec<Letters>,
    motion: [Vec<Affine3A>; 2],
    camera: Mat4,
}
struct Level {
    age: u32,
    number: u32,
    count: u32,
}
struct Cursor {
    row: usize,
    age: u32,
    blink: u32,
    level: Option<Level>,
    confirm: bool,
}
impl Cursor {
    fn new(s: &Campaign) -> Self {
        Self {
            row: usize::from(!s.begun),
            age: 0,
            blink: 0,
            level: None,
            confirm: false,
        }
    }
}
impl Board {
    fn load(game: &Game, ui: &mut Ui) -> Result<Self> {
        let data: toml::Table = toml::from_str(include_str!(
            "../../../../../../content/definitions/screens/story.toml"
        ))?;
        let layout: Layout = data["values"].clone().try_into()?;
        let settings: Settings = toml::Value::Table(game.table("choice_menu")?.values.clone()).try_into()?;
        let scene = Destination::Story.load(game, ui)?;
        ensure!(scene.pieces.len() > 10, "Story menu art");
        let motion = [&settings.panel, &layout.levels.panel].map(|panel| panel.motion(&scene));
        let art = Pieces::new(scene, |piece| match piece {
            0 => settings.panel.opening as usize + 1,
            3..=5 => 3,
            7 => layout.levels.panel.opening as usize + 1,
            8 => layout.levels.count as usize * 2,
            9 => 2,
            _ => 1,
        });
        let font = collection::text_file(game, "msg00.mdt")?;
        let mut hints = vec![];
        for i in 0..6 {
            let text = collection::translation(game, &layout.hints.table, i)?;
            hints.push(collection::letters(game, &font, &text, layout.hints.colour));
        }
        let camera = opengl::perspective(settings.field_of_view.to_radians(), ASPECT, 1., 3000.);
        Ok(Self {
            art,
            settings,
            layout,
            hints,
            motion,
            camera,
        })
    }
    fn rows(&self, s: &Campaign) -> &[Row] {
        let clears = if s.pending_ending.is_some() { 0 } else { s.clears() };
        &self
            .layout
            .menus
            .iter()
            .rev()
            .find(|menu| menu.clears <= clears)
            .unwrap()
            .choices
    }
    fn draw(&self, s: &Campaign, c: &Cursor, ui: &mut Ui) {
        let v = &self.settings;
        let draw =
            |part: &Part, frame, transform| self.art.draw(part.piece, frame, transform, self.camera, false);
        let panel = |part: &Panel, age: u32, index: usize| {
            let frame = age.saturating_sub(1).min(part.opening) as usize;
            draw(&part.part, frame, self.motion[index][frame]);
        };
        let rows = self.rows(s);
        ui.overlay([0, 0, 0, 255]);
        panel(&v.panel, c.age, 0);
        let h = &self.layout.hints;
        draw(&h.part, 0, h.part.at());
        let factor = 544. / 480.;
        for (line, [x, y]) in h.lines.into_iter().enumerate() {
            self.hints[c.row * 2 + line].draw(
                usize::MAX,
                [480. + (x - 320.) * factor, (y + 17.) * factor],
                factor,
                h.advance * factor,
            );
        }
        let lit = c.blink / v.blink % 2 == 1;
        let look = if lit { v.looks.lit } else { v.looks.chosen };
        if c.age >= v.appearing {
            let cursor = rows[c.row].cursor;
            let beside = |part: &Part| at(part.place[0], cursor, part.place[2]);
            draw(&v.bar, 0, beside(&v.bar));
            draw(
                &v.gear.part,
                0,
                beside(&v.gear.part) * Affine3A::from_rotation_z((v.gear.turn * c.age as f32).to_radians()),
            );
            for (i, row) in rows.iter().enumerate() {
                let frame = if i != c.row {
                    v.looks.aside
                } else if c.level.is_some() {
                    v.looks.chosen
                } else {
                    look
                };
                draw(&row.part, frame, row.part.at());
            }
        }
        if let Some(level) = &c.level {
            let l = &self.layout.levels;
            panel(&l.panel, level.age, 1);
            if level.age >= v.appearing {
                draw(
                    &l.number,
                    (level.number + u32::from(lit) * l.count) as usize,
                    l.number.at(),
                );
                draw(&l.word, look, l.word.at());
                if (level.age - v.appearing) % l.beat < l.shown {
                    if level.number > 0 {
                        draw(&l.up, 0, l.up.at());
                    }
                    if level.number + 1 < level.count {
                        draw(
                            &l.down,
                            0,
                            l.down.at() * Affine3A::from_rotation_z(std::f32::consts::PI),
                        );
                    }
                }
            }
        }
        let info = if c.confirm {
            "Restart Story and keep your collection?     Cross   Restart     Circle   Cancel".into()
        } else if c.level.is_some() {
            "Up / Down   Difficulty      Cross   Choose      Circle   Back".into()
        } else if s.pending_ending.is_some() {
            "Continue ending      Cross   Choose      Circle   Back      Select   Mission Test".into()
        } else if !s.begun {
            "Cross   New Game      Select   Mission Test      Circle   Back".into()
        } else {
            format!(
                "{}     {} battles     {} GF     {} borgs           Select   Mission Test",
                s.name,
                s.battles,
                s.energy,
                s.stock.units.len()
            )
        };
        ui.centred(480., 506., 25., &info, if c.confirm { GOLD } else { WHITE });
    }
}

pub(super) fn choose(
    game: &Game,
    s: &Campaign,
    pad: &mut Pad,
    ui: &mut Ui,
    audio: &mut Audio<'_>,
) -> Result<Start> {
    let board = Board::load(game, ui)?;
    let mut c = Cursor::new(s);
    let mut repeat = Repeat::default();
    let mut leaving = None;
    let mut chosen = None;
    let fade = board.layout.fade;
    let settings = &board.settings;
    loop {
        pad.read();
        let b = pad.pressed | repeat.read(pad);
        if b & QUIT != 0 {
            return Ok(Start::Quit);
        }
        c.age += 1;
        if let Some(level) = &mut c.level {
            level.age += 1;
        }
        if let Some((next, tick)) = leaving {
            if c.age - tick >= fade {
                return Ok(next);
            }
        } else if let Some(next) = chosen {
            c.blink += 1;
            if c.blink > settings.wait {
                chosen = None;
                c.blink = 0;
                if c.level.is_none() && matches!(next, Start::Replay(_) | Start::Begin(_)) && s.clears() > 0 {
                    let count = (s.clears() + u32::from(c.row == 1)).min(board.layout.levels.count);
                    c.level = Some(Level {
                        age: 1,
                        number: count - 1,
                        count,
                    });
                } else if matches!(next, Start::Begin(_))
                    && s.begun
                    && (!s.over || s.pending_ending.is_some())
                {
                    c.confirm = true;
                } else {
                    leaving = Some((next, c.age));
                }
            }
        } else if c.age > settings.rest {
            let step = i32::from(b & DOWN != 0) - i32::from(b & UP != 0);
            if b & CIRCLE != 0 {
                audio.sound(123);
                if c.confirm {
                    c.confirm = false
                } else if c.level.take().is_none() {
                    Fade::Black(fade).leave(ui, |ui, _| {
                        board.draw(s, &c, ui);
                        Ok(())
                    })?;
                    return Ok(Start::Back);
                }
            } else if b & SELECT != 0 && !c.confirm && c.level.is_none() {
                audio.sound(122);
                Fade::Black(fade).leave(ui, |ui, _| {
                    board.draw(s, &c, ui);
                    Ok(())
                })?;
                return Ok(Start::MissionTest);
            } else if b & (CROSS | START) != 0 {
                if c.confirm && b & CROSS == 0 {
                    continue;
                }
                let level = c.level.as_ref().map_or(0, |l| l.number);
                let next = match c.row {
                    0 => Start::Continue,
                    1 => Start::Begin(level),
                    _ => Start::Replay(level),
                };
                audio.sound(122);
                if c.confirm {
                    leaving = Some((next, c.age));
                } else {
                    chosen = Some(next);
                    c.blink = 1;
                }
            } else if step != 0 && !c.confirm {
                if let Some(l) = &mut c.level {
                    let number = (l.number as i32 + step).clamp(0, l.count as i32 - 1) as u32;
                    if l.number != number {
                        l.number = number;
                        audio.sound(119);
                    }
                } else if s.begun {
                    c.row = wrap(c.row, step, board.rows(s).len());
                    audio.sound(119);
                }
            }
        }
        if leaving.is_some_and(|(_, tick)| tick == c.age) {
            audio.fade_ticks(fade);
        }
        ui.begin();
        board.draw(s, &c, ui);
        if let Some((_, tick)) = leaving {
            ui.veil([0, 0, 0, ((c.age - tick + 1) * 255 / fade) as u8]);
        } else if c.age < fade {
            ui.veil(Fade::Light(fade).colour(c.age, false));
        }
        ui.finish();
    }
}

#[cfg(all(feature = "preview", not(target_os = "vita")))]
pub(in crate::app::menu) fn exercise(game: &Game, ui: &mut Ui, audio: &mut Audio<'_>) -> Result<()> {
    let mut session = Session::open(game)?;
    let s = &mut session.campaign;
    let board = Board::load(game, ui)?;
    let mut cursor = Cursor::new(s);
    for (name, age, row, level) in [
        ("arriving", 9, 1, None),
        ("new", 40, 1, None),
        ("continue", 55, 0, None),
        ("replay", 90, 2, None),
        ("level", 125, 1, Some(2)),
        ("highest", 147, 1, Some(7)),
    ] {
        s.begun = age >= 55;
        s.level = if age >= 90 { 2 } else { 0 };
        cursor.age = age;
        cursor.row = row;
        cursor.level = level.map(|number| Level {
            age: 35,
            number,
            count: 8,
        });
        ui.begin();
        board.draw(s, &cursor, ui);
        screenshot(ui, &format!("start-{name}.ppm"))?;
        ui.finish();
    }
    drop(board);
    let pad = |taps: &[(usize, u32)], tail: usize| {
        let mut script = std::collections::VecDeque::new();
        for &(wait, button) in taps {
            script.extend(std::iter::repeat_n(0, wait));
            script.push_back(button);
        }
        script.extend(std::iter::repeat_n(0, tail));
        Pad {
            script: Some(script),
            ..Default::default()
        }
    };
    ensure!(
        choose(game, s, &mut pad(&[(24, SELECT)], 1), ui, audio)? == Start::MissionTest,
        "Mission Test shortcut"
    );
    ensure!(
        choose(
            game,
            s,
            &mut pad(
                &[
                    (22, DOWN),
                    (1, CROSS),
                    (53, UP),
                    (2, CROSS),
                    (37, CIRCLE),
                    (1, CIRCLE),
                    (1, CIRCLE)
                ],
                0
            ),
            ui,
            audio
        )? == Start::Back,
        "Cancel restart"
    );
    ensure!(
        choose(
            game,
            s,
            &mut pad(&[(22, DOWN), (1, CROSS), (53, UP), (2, CROSS), (37, CROSS)], 40),
            ui,
            audio
        )? == Start::Begin(1),
        "Restart level"
    );
    let mission = game.missions[0].clone();
    s.cleared.entry(0).or_default().insert(mission.clone());
    let original = s.clone();
    let mut input = pad(
        &[
            (22, UP),
            (1, CROSS),
            (54, UP),
            (2, CROSS),
            (117, CROSS),
            (55, CROSS),
            (38, CROSS),
            (70, CROSS),
            (18, CROSS), // Confirm the selected replay force.
        ],
        142,
    );
    ensure!(
        matches!(session.run(game, &mut input, ui, audio, false)?, Action::Fight(0)),
        "Replay mission handoff"
    );
    ensure!(
        session.take_battle() == Some(0) && session.campaign.replaying() && session.campaign.level == 0,
        "Replay level"
    );
    let mut scene = game.deploy(session.campaign.plan(game, &mission)?, 284857219, true)?;
    ending::preview(&mut scene)?;
    session.finish(
        game,
        0,
        &scene,
        scene.battle.outcome() == Some(BattleOutcome::Won(0)),
    )?;
    drop(scene);
    let mut leave = pad(&[(32, START), (45, CIRCLE), (45, CIRCLE)], 30);
    ensure!(
        matches!(session.run(game, &mut leave, ui, audio, false)?, Action::Back),
        "Replay exit"
    );
    let played = &session.campaign;
    ensure!(
        !played.replaying()
            && played.level == original.level
            && played.records == original.records
            && played.battles == original.battles
            && played.places == original.places
            && played.energy == original.energy
            && played.cleared == original.cleared
            && played.stock.units[0].experience > 0,
        "Replay changed Story progression or lost experience"
    );
    checkpoint!(
        "Story menu: Mission Test, restart cancellation, level selection, replay battle, rewards and map return passed"
    );
    Ok(())
}
