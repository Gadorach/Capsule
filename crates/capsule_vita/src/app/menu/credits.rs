//! Staff roll on the screen in the title room. The gap after a line and
//! its kind are the first two digits, including for the picture rows.
use super::*;
use crate::render::screen::{self, Pieces};
use serde::Deserialize;
use std::collections::VecDeque;

#[derive(Deserialize)]
struct Layout {
    screen: usize,
    speed: f32,
    top: f32,
    turn: f32,
    end: usize,
    words: Words,
    pictures: Pictures,
    last: Last,
    own: Vec<toml::Table>,
}
#[derive(Deserialize)]
struct Words {
    place: [f32; 3],
    step: [f32; 2],
    columns: usize,
    first_code: usize,
    low_line: Low,
}
#[derive(Deserialize)]
struct Low {
    letter: char,
    like: char,
    drop: f32,
}
#[derive(Deserialize)]
struct Pictures {
    first: usize,
    place: [f32; 3],
}
#[derive(Deserialize)]
struct Last {
    kind: usize,
    height: f32,
    ticks: u32,
}

struct Line {
    parts: Vec<(usize, Affine3A)>,
    look: usize,
    start: f32,
    gap: f32,
    last: bool,
}
struct Shown {
    line: usize,
    y: f32,
    wait: Option<u32>,
}
struct Roll {
    layout: Layout,
    lines: Vec<Line>,
    shown: VecDeque<Shown>,
    next: usize,
    way: f32,
}

impl Roll {
    fn load(game: &Game) -> Result<Self> {
        let table = game.table("staff_roll")?;
        let mut layout: Layout = toml::Value::Table(table.values.clone()).try_into()?;
        let mut lines = Vec::new();
        let turn = Affine3A::from_rotation_y(layout.turn.to_radians());
        let words = &layout.words;
        let own = std::mem::take(&mut layout.own);
        for row in own.iter().chain(&table.rows) {
            let text = row["text"].as_table().context("Staff line")?;
            let text = text
                .get("en")
                .or_else(|| text.get("ja"))
                .or_else(|| text.values().next())
                .and_then(toml::Value::as_str)
                .context("Staff words")?;
            let mut chars = text.chars();
            let kind = chars.next().and_then(|c| c.to_digit(10)).context("Staff kind")? as usize;
            if kind == layout.end {
                break;
            }
            let spacing = chars.next().and_then(|c| c.to_digit(10)).context("Staff gap")? as usize;
            let gap = game
                .field("staff_gaps", spacing, "gap")?
                .as_integer()
                .context("Staff gap")? as f32;
            let mut parts = Vec::new();
            let (start, look) = if kind >= layout.pictures.first {
                let i = kind - layout.pictures.first;
                let id = game
                    .field("staff_pictures", i, "piece")?
                    .as_integer()
                    .context("Credit art")? as usize;
                let lower = game
                    .field("staff_pictures", i, "lower")?
                    .as_integer()
                    .context("Picture height")? as f32;
                let [x, y, z] = layout.pictures.place;
                parts.push((id, Affine3A::from_translation(Vec3::new(x, 0., z)) * turn));
                (y - lower, 0)
            } else {
                let letters = &game.table("staff_letters")?.rows;
                let first = (words.columns as f32 - chars.clone().count() as f32) * 0.5;
                let [x, y, z] = words.place;
                for (i, ch) in chars.enumerate() {
                    let (ch, drop) = if ch == words.low_line.letter {
                        (words.low_line.like, words.low_line.drop)
                    } else {
                        (ch, 0.)
                    };
                    let code = (ch as usize).saturating_sub(words.first_code);
                    if code == 0 || code >= letters.len() {
                        continue;
                    }
                    let id = letters[code]["piece"].as_integer().context("Staff glyph")? as usize;
                    let along = first + i as f32;
                    let p = Vec3::new(x + words.step[0] * along, -drop, z + words.step[1] * along);
                    parts.push((id, Affine3A::from_translation(p) * turn));
                }
                (y, kind)
            };
            lines.push(Line {
                parts,
                look,
                start,
                gap,
                last: kind == layout.last.kind,
            });
        }
        ensure!(
            layout.speed > 0. && lines.last().is_some_and(|l| l.last),
            "Incomplete staff roll"
        );
        Ok(Self {
            layout,
            lines,
            shown: VecDeque::new(),
            next: 0,
            way: 0.,
        })
    }
    fn art(&self, game: &Game) -> Result<Pieces> {
        let scene = screen::scene(&game.library, "staff00_mdl.arc")?;
        let mut looks = vec![0; scene.pieces.len()];
        *looks
            .get_mut(self.layout.screen)
            .context("Missing staff screen")? = 1;
        for line in &self.lines {
            for &(id, _) in &line.parts {
                let count = looks.get_mut(id).context("Missing credit art")?;
                *count = (*count).max(line.look + 1);
            }
        }
        Ok(Pieces::new(scene, |i| looks[i]))
    }
    fn step(&mut self) -> bool {
        let alone = self.shown.len() == 1;
        for shown in &mut self.shown {
            if !self.lines[shown.line].last {
                shown.y += self.layout.speed
            } else if let Some(wait) = &mut shown.wait {
                *wait = wait.saturating_sub(1);
            } else {
                shown.y = (shown.y + self.layout.speed).min(self.layout.last.height);
                if alone {
                    shown.wait = Some(self.layout.last.ticks);
                }
            }
        }
        while self
            .shown
            .front()
            .is_some_and(|line| line.y >= self.layout.top || line.wait == Some(0))
        {
            self.shown.pop_front();
        }
        self.way += self.layout.speed;
        if self.next < self.lines.len() && (self.next == 0 || self.way >= self.lines[self.next - 1].gap) {
            self.shown.push_back(Shown {
                line: self.next,
                y: self.lines[self.next].start,
                wait: None,
            });
            self.way = 0.;
            self.next += 1;
        }
        !self.shown.is_empty()
    }
    fn draw(&self, art: &Pieces, desk: &mut desk::Desk) -> Result<()> {
        desk.show(589., None)?;
        let camera = desk.options_camera()?;
        art.show(self.layout.screen, camera);
        for shown in &self.shown {
            let line = &self.lines[shown.line];
            let at = Affine3A::from_translation(Vec3::Y * shown.y);
            for &(id, local) in &line.parts {
                art.draw(id, line.look, at * local, camera, true);
            }
        }
        Ok(())
    }
}

pub(super) fn show(
    game: &Game,
    desk: &mut desk::Desk,
    ui: &mut Ui,
    pad: &mut Pad,
    audio: &mut Audio<'_>,
) -> Result<bool> {
    let mut roll = Roll::load(game)?;
    let art = roll.art(game)?;
    audio.fade();
    let mut tick = 0;
    Fade::Black(32).enter(ui, |_, _| roll.draw(&art, desk))?;
    while roll.step() {
        pad.read();
        if pad.pressed & QUIT != 0 {
            return Ok(false);
        }
        if pad.pressed & (CIRCLE | START) != 0 {
            break;
        }
        tick += 1;
        if tick == 32 {
            audio.music(&game.library, 24, 1.);
        }
        ui.begin();
        roll.draw(&art, desk)?;
        ui.finish();
    }
    Fade::Black(32).leave(ui, |_, _| roll.draw(&art, desk))?;
    audio.fade();
    audio.music(&game.library, 29, 1.);
    Ok(true)
}

#[cfg(all(feature = "preview", not(target_os = "vita")))]
pub(super) fn capture(game: &Game, desk: &mut desk::Desk, ui: &mut Ui, audio: &mut Audio<'_>) -> Result<()> {
    let mut roll = Roll::load(game)?;
    let art = roll.art(game)?;
    let mut tick = 0;
    let mut final_frame = false;
    while roll.step() {
        tick += 1;
        ensure!(tick < 20000, "Staff roll stalled");
        let last = roll.shown.front().is_some_and(|s| s.wait.is_some());
        if [10, 150, 320, 600, 1600, 3000].contains(&tick) || last && !final_frame {
            ui.begin();
            roll.draw(&art, desk)?;
            let name = if last {
                "credits-last.ppm".to_owned()
            } else {
                format!("credits-{tick}.ppm")
            };
            screenshot(ui, &name)?;
            ui.finish();
            final_frame |= last;
        }
    }
    ensure!(
        final_frame && roll.next == roll.lines.len(),
        "Missing last credit"
    );
    let mut pad = Pad {
        script: Some([0; 40].into_iter().chain([CIRCLE]).collect()),
        ..Default::default()
    };
    ensure!(show(game, desk, ui, &mut pad, audio)?, "Return to options");
    checkpoint!(
        "Staff roll: {} lines in {tick} ticks; cancel returned to options",
        roll.lines.len()
    );
    Ok(())
}
