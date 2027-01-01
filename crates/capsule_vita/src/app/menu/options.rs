//! Options belong to the console, independent of the current Story or disc.
use super::*;
use serde::{Deserialize, Serialize};
use std::{
    fs::File,
    io::{Read, Write},
    path::Path,
};

#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq)]
#[serde(deny_unknown_fields)]
pub(in crate::app) struct Options {
    pub music: usize,
    pub effects: usize,
    pub voices: usize,
    pub mono: bool,
    pub workers: usize,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            music: 100,
            effects: 100,
            voices: 100,
            mono: false,
            workers: 2,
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
