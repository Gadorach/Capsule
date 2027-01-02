//! Options belong to the console, independent of the current Story or disc.
use super::*;
use crate::render::screen::{self, Pieces};
use serde::{Deserialize, Serialize};
use std::{
    fs::File,
    io::{Read, Write},
    path::Path,
};

// optn00's console widgets use the same world camera as the title room.
// Keep their original row heights and move the cursor along the TV plane.
pub(super) struct Television(Pieces);
pub(super) const ORDER: [usize; 8] = [3, 0, 1, 2, 4, 5, 6, 7];

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) enum Panel {
    #[default]
    Settings,
    More,
    Cheats,
    Details,
}

// Mirror OptionScene's row order. The last five entries have no gameplay
// implementation in the reference project either.
const TOOLS: [&str; 7] = [
    "BORG PICKER",
    "BORG EDITOR",
    "INF HP",
    "INF AMMO",
    "INF JMP/FLT",
    "INF GF ENR",
    "INF SP ENR",
];
const ROWS: [f32; 7] = [635., 585., 545., 505., 455., 415., 375.];
#[derive(Debug, Default, Serialize, Deserialize, Clone, Copy, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Tools {
    pub picker: bool,
    pub editor: bool,
}

impl Menu {
    // Only the two source rows in More can leave this part of the TV.
    // Keep Circle local until the main settings page is reached again.
    pub(super) fn tv_input(&mut self, b: u32) -> TvAction {
        let delta = i32::from(b & DOWN != 0) - i32::from(b & UP != 0);
        let accept = b & (CROSS | START) != 0;
        let back = b & CIRCLE != 0;
        match self.tv_page {
            Panel::Settings => {
                if self.row != 6 || !accept || back {
                    return TvAction::Main;
                }
                self.tv_page = Panel::More;
                self.row = 0;
            }
            Panel::More => {
                if back {
                    self.tv_page = Panel::Settings;
                    self.row = 6;
                } else if accept && self.row == 1 {
                    return TvAction::Credits;
                } else if accept {
                    self.tv_page = Panel::Cheats;
                    self.row = 0;
                } else {
                    self.row = wrap(self.row, delta, 2);
                }
            }
            Panel::Cheats => {
                if back {
                    self.tv_page = Panel::More;
                    self.row = 0;
                } else if b & TRIANGLE != 0 {
                    self.tv_page = Panel::Details;
                } else if accept || b & (LEFT | RIGHT) != 0 {
                    let option = match self.row {
                        0 => &mut self.options.tools.picker,
                        1 => &mut self.options.tools.editor,
                        _ => return TvAction::Refused,
                    };
                    *option = if accept { !*option } else { b & LEFT != 0 };
                } else {
                    self.row = wrap(self.row, delta, TOOLS.len());
                }
            }
            Panel::Details => {
                if back || accept || b & TRIANGLE != 0 {
                    self.tv_page = Panel::Cheats;
                }
            }
        }
        TvAction::Handled
    }
}

#[derive(PartialEq, Debug)]
pub(super) enum TvAction {
    Main,
    Handled,
    Refused,
    Credits,
}

impl Television {
    pub fn load(game: &Game) -> Result<Self> {
        let scene = screen::scene(&game.library, "optn00_mdl.arc")?;
        ensure!(scene.pieces.len() >= 23, "Incomplete option screen");
        let pieces = Pieces::new(scene, |id| match id {
            8 | 9 | 19 | 20 => 2,
            18 => 6,
            0..=7 | 10..=13 | 22 => 1,
            _ => 0,
        });
        Ok(Self(pieces))
    }

    pub fn draw(&self, menu: &Menu, view: Mat4, ui: &mut Ui) {
        let a = &self.0;
        let opts = &menu.options;
        let selected = menu.row;
        let row = if menu.tv_page == Panel::Settings {
            [585., 545., 505., 635., 455., 405., 285., 235.][selected]
        } else {
            ROWS[selected]
        };
        // The source bar's local x-axis follows the glass, including
        // the rotation of the TV. Positive local y points upwards.
        let plane = a.place(0);
        let mut cursor = plane;
        cursor.translation.y = row;
        let turn = Affine3A::from_rotation_z((-2.8125 * (ui.frames % 128) as f32).to_radians());
        a.draw(22, 0, a.place(22), view, true);
        let matrix = view * Mat4::from(plane) * Mat4::from_scale(Vec3::new(1., -1., 1.));
        let colour = |row| if selected == row { GOLD } else { [80, 216, 94, 255] };
        if menu.tv_page == Panel::Details {
            ui.tv_word(matrix, 27., 0., 23., TOOLS[selected], GOLD);
            let lines: &[&str] = match selected {
                0 => &[
                    "OPEN FORCE EDIT FROM THE DESK.",
                    "PRESS SELECT IN WAREHOUSE.",
                    "CHOOSE A BORG AND COLOUR.",
                    "CROSS ADDS ONE COPY.",
                    "EXIT FORCE EDIT TO SAVE.",
                ],
                1 => &[
                    "OPEN FORCE EDIT FROM THE DESK.",
                    "PRESS SELECT ON A BORG SHEET.",
                    "LEFT / RIGHT SETS STORY LEVEL.",
                    "CROSS APPLIES. CIRCLE CANCELS.",
                    "E MARKS AN EDITED COPY.",
                    "VS AND CHALLENGE USE EARNED LEVELS.",
                ],
                _ => &["THIS OPTION IS UNAVAILABLE."],
            };
            for (i, line) in lines.iter().enumerate() {
                ui.tv_word(matrix, 27., 66. + i as f32 * 43., 16., line, WHITE);
            }
            ui.pad_symbol(42., 400., CIRCLE, 30.);
            ui.submit_tv(matrix);
            ui.tv_word(matrix, 67., 400., 17., "BACK", GOLD);
            return;
        }
        a.draw(0, 0, cursor, view, true);
        a.draw(
            if menu.tv_page == Panel::Settings && selected >= 6 {
                2
            } else {
                1
            },
            0,
            cursor * turn,
            view,
            true,
        );
        if menu.tv_page == Panel::More {
            ui.tv_word(matrix, 27., 0., 24., "CHEATS", colour(0));
            let mut credit = a.place(6);
            credit.translation.y = ROWS[1];
            a.paint(
                6,
                0,
                credit,
                view,
                true,
                if selected == 1 {
                    [1., 0.85, 0.15, 1.]
                } else {
                    [0.2, 0.8, 0.2, 1.]
                },
            );
            Self::hints(ui, matrix, CROSS, "OPEN");
            return;
        }
        if menu.tv_page == Panel::Cheats {
            for (i, enabled) in [opts.tools.picker, opts.tools.editor].into_iter().enumerate() {
                for (id, lit) in [(19, enabled), (20, !enabled)] {
                    let mut word = a.place(id);
                    word.translation.y = ROWS[i];
                    a.draw(id, usize::from(lit), word, view, true);
                }
            }
            for (i, text) in TOOLS.iter().enumerate() {
                let ink = if i < 2 {
                    colour(i)
                } else if selected == i {
                    [180, 180, 180, 255]
                } else {
                    [105, 105, 105, 255]
                };
                ui.tv_word(matrix, 27., 635. - ROWS[i], 21., text, ink);
            }
            ui.tv_word(
                matrix,
                27.,
                350.,
                16.,
                if selected < 2 {
                    "LEFT  ON      RIGHT  OFF"
                } else {
                    "UNAVAILABLE"
                },
                WHITE,
            );
            Self::hints(ui, matrix, TRIANGLE, "DETAILS");
            return;
        }
        for (id, lit) in [
            (3, selected == 3),
            (4, selected < 3),
            (7, selected == 7),
            (11, selected == 0),
            (12, selected == 1),
            (13, selected == 2),
        ] {
            let colour = if lit {
                [1., 0.85, 0.15, 1.]
            } else {
                [0.2, 0.8, 0.2, 1.]
            };
            a.paint(id, 0, a.place(id), view, true, colour);
        }
        for (id, look) in [(8, usize::from(!opts.mono)), (9, usize::from(opts.mono)), (10, 0)] {
            a.draw(id, look, a.place(id), view, true);
        }
        for (i, level) in [opts.music, opts.effects, opts.voices].into_iter().enumerate() {
            let mut bars = a.place(18);
            bars.translation.y -= 40. * i as f32;
            a.draw(18, level.div_ceil(20), bars, view, true);
            ui.tv_word(
                matrix,
                188.,
                50. + 40. * i as f32,
                18.,
                &format!("{level:3}%"),
                colour(i),
            );
        }
        ui.tv_word(matrix, 27., 180., 21., "WORKERS", colour(4));
        ui.tv_word(matrix, 298., 180., 21., &opts.workers.to_string(), colour(4));
        ui.tv_word(matrix, 27., 230., 21., "REPLAY OPENING", colour(5));
        ui.tv_word(matrix, 27., 350., 23., "MORE", colour(6));
        #[cfg(target_os = "vita")]
        ui.tv_word(
            matrix,
            27.,
            273.,
            16.,
            &format!("CPU {} MHZ", crate::diagnostics::clock_mhz()),
            WHITE,
        );
        #[cfg(vita_debugger)]
        ui.tv_word(
            matrix,
            27.,
            309.,
            15.,
            menu.remote.status.as_deref().unwrap_or("SQUARE  VITADEBUGGER"),
            WHITE,
        );
        if selected < 3 {
            ui.tv_word(matrix, 27., 439., 14., "D-PAD 5%    L / R 1%", WHITE);
        }
    }
    fn hints(ui: &mut Ui, matrix: Mat4, key: u32, label: &str) {
        for (x, k, text) in [(42., key, label), (308., CIRCLE, "BACK")] {
            ui.pad_symbol(x, 400., k, 30.);
            ui.submit_tv(matrix);
            ui.tv_word(matrix, x + 25., 400., 17., text, GOLD);
        }
    }
}

#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq)]
#[serde(deny_unknown_fields)]
pub(in crate::app) struct Options {
    pub music: usize,
    pub effects: usize,
    pub voices: usize,
    pub mono: bool,
    pub workers: usize,
    #[serde(default)]
    pub tools: Tools,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            music: 100,
            effects: 100,
            voices: 100,
            mono: false,
            workers: 2,
            tools: Tools::default(),
        }
    }
}
#[derive(Serialize, Deserialize, PartialEq)]
struct Saved {
    generation: u32,
    options: Options,
}
impl Saved {
    fn read(root: &Path, slot: u32) -> Result<Option<Self>> {
        let path = root.join(format!("options-{slot}.toml"));
        let file = match File::open(path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            file => file?,
        };
        let mut text = String::new();
        file.take(1025).read_to_string(&mut text)?;
        ensure!(text.len() <= 1024, "Options file too large");
        let saved: Self = toml::from_str(&text)?;
        let o = saved.options;
        ensure!(
            saved.generation > 0
                && saved.generation % 2 == slot
                && (1..=3).contains(&o.workers)
                && o.music <= 100
                && o.effects <= 100
                && o.voices <= 100,
            "Invalid options"
        );
        Ok(Some(saved))
    }
    fn latest(root: &Path) -> Option<Self> {
        (0..2)
            .filter_map(|slot| match Self::read(root, slot) {
                Ok(value) => value,
                Err(e) => {
                    checkpoint!("Ignoring invalid options {slot}: {e:#}");
                    None
                }
            })
            .max_by_key(|s| s.generation)
    }
}
impl Options {
    pub(super) fn load() -> Self {
        crate::campaign::save_root()
            .and_then(|p| Saved::latest(&p))
            .map(|s| s.options)
            .unwrap_or_default()
    }
    pub(super) fn save(&self) -> Result<()> {
        if let Some(root) = crate::campaign::save_root() {
            self.save_at(&root)?;
        }
        Ok(())
    }
    fn save_at(&self, root: &Path) -> Result<()> {
        let last = Saved::latest(root);
        if last.as_ref().is_some_and(|s| s.options == *self) {
            return Ok(());
        }
        let generation = last
            .map_or(0, |s| s.generation)
            .checked_add(1)
            .context("Options generation overflow")?;
        let slot = generation % 2;
        let next = Saved {
            generation,
            options: *self,
        };
        let text = toml::to_string(&next)?;
        std::fs::create_dir_all(root)?;
        let mut file = File::create(root.join(format!("options-{slot}.toml")))?;
        file.write_all(text.as_bytes())?;
        file.flush()?;
        #[cfg(not(target_os = "vita"))]
        file.sync_all()?;
        drop(file);
        ensure!(
            Saved::read(root, slot)?.as_ref() == Some(&next),
            "Options verification failed"
        );
        Ok(())
    }
    pub(in crate::app) fn levels(&self) -> crate::audio::Cue {
        crate::audio::Cue::Levels(
            capsule_audio::mixer::Levels {
                music: self.music as f32 / 100.,
                effects: self.effects as f32 / 100.,
                voices: self.voices as f32 / 100.,
                ..Default::default()
            },
            self.mono,
        )
    }
    pub(super) fn change(&mut self, row: usize, step: i32) {
        // D-pad moves five percent, shoulder buttons fine-tune one percent.
        let delta = if step.abs() >= 10 { step.signum() } else { step * 5 };
        let adjust = |v: usize| (v as i32 + delta).clamp(0, 100) as usize;
        match row {
            0 => self.music = adjust(self.music),
            1 => self.effects = adjust(self.effects),
            2 => self.voices = adjust(self.voices),
            3 => self.mono = !self.mono,
            4 => self.workers = 1 + wrap(self.workers - 1, step.signum(), 3),
            _ => (),
        }
    }
}

#[cfg(all(feature = "preview", not(target_os = "vita")))]
pub(super) fn check_audio(game: &Game) -> Result<()> {
    let mut settings = Options {
        music: 0,
        ..Default::default()
    };
    let mut audio = Prepared::load(&game.library, Some(29))
        .with_cue(settings.levels())
        .start(&game.library);
    let mut frames = vec![[0.; 2]; 48000];
    audio.render_samples(&mut frames);
    ensure!(frames.iter().all(|f| *f == [0.; 2]), "Muted title start");
    for mono in [false, true, false] {
        settings.music = 75;
        settings.mono = mono;
        audio.send(settings.levels());
        audio.render_samples(&mut frames);
        ensure!(frames.iter().any(|[l, _]| l.abs() > 0.0001), "Silent title track");
        ensure!(frames.iter().all(|[l, r]| l == r) == mono, "Channel selection");
    }
    checkpoint!("Options: muted start, stereo, mono, stereo and defaults passed");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn older_preferences_leave_the_warehouse_tools_off() -> Result<()> {
        let old: Options = toml::from_str("music=100\neffects=90\nvoices=80\nmono=false\nworkers=2")?;
        assert_eq!(old.tools, Tools::default());
        let enabled = Options {
            tools: Tools {
                picker: true,
                editor: true,
            },
            ..old
        };
        assert_eq!(toml::from_str::<Options>(&toml::to_string(&enabled)?)?, enabled);
        Ok(())
    }

    #[test]
    fn levels_are_bounded_and_keep_the_previous_generation() -> Result<()> {
        let mut prefs = Options::default();
        prefs.change(0, 1);
        prefs.change(1, -1);
        prefs.change(1, -10);
        prefs.change(3, 1);
        prefs.change(4, 1);
        for _ in 0..25 {
            prefs.change(2, -1);
        }
        assert_eq!(
            (
                prefs.music,
                prefs.effects,
                prefs.voices,
                prefs.mono,
                prefs.workers
            ),
            (100, 94, 0, true, 3)
        );
        let root = std::env::temp_dir().join(format!("capsule-options-{}-{}", std::process::id(), micros()));
        std::fs::create_dir(&root)?;
        assert!(Saved::latest(&root).is_none());
        prefs.save_at(&root)?;
        prefs.save_at(&root)?;
        assert_eq!(Saved::latest(&root).unwrap().generation, 1);
        Options::default().save_at(&root)?;
        assert_eq!(Saved::latest(&root).unwrap().options, Options::default());
        let path = root.join("options-0.toml");
        std::fs::write(&path, "generation = 2\n[options]\nmusic = 50")?;
        assert_eq!(Saved::latest(&root).unwrap().options, prefs);
        std::fs::write(
            &path,
            "generation = 2\n[options]\nmusic = 101\neffects = 50\nvoices = 50\nmono = false\nworkers = 3",
        )?;
        assert_eq!(Saved::latest(&root).unwrap().options, prefs);
        std::fs::remove_dir_all(root)?;
        Ok(())
    }
}
