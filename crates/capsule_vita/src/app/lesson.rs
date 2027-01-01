//! The first battle and the garage use the same G RED lesson panels.
//! Stage all artwork and audio before the battle clock starts.
use super::*;
use crate::{
    audio::{Audio, Cue},
    campaign::number,
    render::{
        letters::{Letters, width},
        screen::{self, ASPECT, Pieces},
    },
};
use capsule_content::{asset::AssetReference, definition::campaign::StoryStep};
use capsule_model::text::{TextFile, TextToken};
use glam::{Affine3A, Vec3, camera::rh::proj::opengl};
use serde::Deserialize;
use std::time::Duration;

const UNIT: f32 = 544. / 480.;
#[derive(Deserialize)]
struct Settings {
    opening: u32,
    letter: u32,
    rest: u32,
    advance: f32,
    middle: f32,
    place: [f32; 3],
    fewest_lines: usize,
    panels: Vec<Panel>,
    speaker: Speaker,
    columns: Columns,
}
#[derive(Deserialize)]
struct Columns {
    fewest: f32,
    most: f32,
}
#[derive(Deserialize)]
struct Panel {
    piece: usize,
    top: f32,
}
#[derive(Deserialize)]
struct Speaker {
    piece: usize,
    place: [f32; 3],
    step: f32,
    still: usize,
    looks: usize,
}

struct Page {
    voice: Option<Cue>,
    panel: usize,
    width: f32,
    words: Letters,
    count: u32,
}
pub(super) struct Lesson {
    pub wait: u64,
    settings: Settings,
    panels: Pieces,
    pages: Vec<Page>,
    force: bool,
}
impl Lesson {
    pub fn mission(game: &Game, index: usize) -> Result<Option<Self>> {
        let steps = &game.library.missions[&game.missions[index]].dialogue;
        if steps.is_empty() {
            return Ok(None);
        }
        Self::load(game, steps, false).map(Some)
    }
    pub fn force(game: &Game) -> Result<Self> {
        let mut steps = vec![];
        for row in &game.table("force_lesson")?.rows {
            steps.push(toml::Value::Table(row.clone()).try_into()?);
        }
        Self::load(game, &steps, true)
    }
    fn load(game: &Game, steps: &[StoryStep], force: bool) -> Result<Self> {
        let settings: Settings = toml::Value::Table(game.table("lesson")?.values.clone()).try_into()?;
        let lib = &game.library;
        let palette = lib.palettes.values().next().context("Lesson palette")?;
        let messages: TextFile = lib
            .assets
            .decode(&AssetReference::whole("msg01.mdt".to_owned().try_into()?))?;
        let mut pages = Vec::new();
        let mut wait = 0;
        let mut voice = None;
        for step in steps {
            let v = &step.values;
            match step.act.as_str() {
                "wait" => wait = number(v, "ticks") as u64,
                "voice" => voice = Audio::lesson_clip(lib, number(v, "speaker"), number(v, "clip")),
                "say" => {
                    let id = number(v, "text") as usize;
                    let text = messages
                        .groups
                        .first()
                        .and_then(|g| g.get(id))
                        .context("Missing lesson")?;
                    let lines = text.split(|t| *t == TextToken::Line).count();
                    let panel = lines
                        .saturating_sub(settings.fewest_lines)
                        .min(settings.panels.len() - 1);
                    let count = text.iter().filter(|t| matches!(t, TextToken::Letter(_))).count() as u32;
                    let columns = width(text, lib.letter_width).min(settings.columns.most);
                    pages.push(Page {
                        voice: voice.take(),
                        panel,
                        width: columns,
                        words: Letters::new(&messages, palette, text, lib.letter_width, 0),
                        count,
                    });
                }
                "end" => break,
                _ => {}
            }
        }
        let mut panels = Pieces::sampled(
            screen::scene(lib, "fmg00_mdl.arc")?,
            |i| {
                if i == settings.speaker.piece {
                    settings.speaker.looks
                } else {
                    (2. * settings.columns.most) as usize + 1
                }
            },
            |i, n| {
                if i == settings.speaker.piece {
                    [n as f32; 3]
                } else {
                    [0., 0., n as f32 / 2.]
                }
            },
        );
        panels.upload();
        Ok(Self {
            wait,
            settings,
            panels,
            pages,
            force,
        })
    }
    fn draw(&self, page: &Page, age: u32, closing: Option<u32>, ui: &mut Ui) {
        let s = &self.settings;
        let projection = opengl::perspective(30f32.to_radians(), ASPECT, 10., 1500.);
        let panel = &s.panels[page.panel];
        let ticks = closing.map_or(age.min(s.opening), |start| s.opening.saturating_sub(age - start));
        let width = page.width.max(s.columns.fewest);
        let shape = width * (std::f32::consts::FRAC_PI_2 * ticks as f32 / s.opening as f32).sin();
        self.panels.draw(
            panel.piece,
            (shape * 2.).round() as usize,
            Affine3A::from_translation(s.place.into()),
            projection,
            false,
        );
        if ticks == s.opening && closing.is_none() {
            let shown = (age - s.opening) / s.letter;
            let mut position = Vec3::from(s.speaker.place);
            position.x += s.speaker.step * (width - s.columns.fewest);
            let look = if shown >= page.count {
                s.speaker.still
            } else {
                shown as usize % s.speaker.looks
            };
            self.panels.draw(
                s.speaker.piece,
                look,
                Affine3A::from_translation(position),
                projection,
                false,
            );
            let x = 480. + (s.middle - 320. - page.width * s.advance / 2.) * UNIT;
            // The Vita projection centres the panel lower than the flat
            // text layer. Keep the first line clear of the top border.
            page.words.draw(
                shown as usize,
                [x, (panel.top + 26.) * UNIT],
                UNIT,
                s.advance * UNIT,
            );
        }
        if self.force {
            ui.rect([0., 447., 960., 97.], [8, 18, 40, 255]);
        } else {
            ui.rect([0., 492., 960., 52.], DARK);
        }
        let hint = if self.force {
            "Cross: Next    Start: Skip lesson    /    Force Edit: Cross add/remove    Triangle reorder"
        } else {
            "Cross: Next    Start: Skip lesson    /    Battle: Square attack   Circle special   Cross jump"
        };
        ui.centred(480., if self.force { 481. } else { 503. }, 22., hint, WHITE);
    }
    pub fn show(
        &mut self,
        pad: &mut Pad,
        ui: &mut Ui,
        mut behind: impl FnMut(&mut Ui),
        mut play: impl FnMut(Cue),
    ) -> Result<bool> {
        let s = &self.settings;
        'pages: for i in 0..self.pages.len() {
            if let Some(clip) = self.pages[i].voice.take() {
                play(clip)
            }
            let page = &self.pages[i];
            let complete = s.opening + s.letter * page.count;
            let mut age = 0;
            let mut closing = None;
            loop {
                pad.read();
                if pad.pressed & QUIT != 0 {
                    return Ok(false);
                }
                if pad.pressed & START != 0 {
                    break 'pages;
                }
                if closing.is_none() && pad.pressed & (CROSS | CIRCLE) != 0 {
                    if age < complete {
                        age = complete;
                    } else if age >= complete + s.rest {
                        closing = Some(age);
                    }
                }
                if closing.is_some_and(|start| age >= start + s.opening) {
                    break;
                }
                ui.begin();
                behind(ui);
                ui.overlay([0, 0, 0, 60]);
                self.draw(page, age, closing, ui);
                #[cfg(all(feature = "preview", not(target_os = "vita")))]
                if std::env::var_os("CAPSULE_CAPTURE").is_some() {
                    if age == complete {
                        screenshot(
                            ui,
                            &format!("lesson-{}-{i}.ppm", if self.force { "force" } else { "battle" }),
                        )?;
                        ui.finish();
                        break;
                    }
                    age = complete - 1;
                }
                ui.finish();
                age += 1;
            }
        }
        play(Cue::Silence(Duration::from_millis(80)));
        // Do not feed a held confirm into Jump when the lesson closes.
        pad.reserved |= pad.raw;
        Ok(true)
    }
}
