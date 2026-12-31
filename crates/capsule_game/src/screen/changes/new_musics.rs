use std::collections::BTreeMap;
use std::path::PathBuf;

use capsule_content::definition::audio::SoundName;
use capsule_content::definition::common::DefinitionId;
use capsule_content::library::ContentLibrary;
use capsule_screen::board::SoundOrder;

use crate::audio::SoundRequest;

/// What is played instead of a piece of music.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NewMusic {
    /// Another one of the content.
    Known(SoundName),
    /// A file of the player.
    File(PathBuf),
}

impl NewMusic {
    /// Plays it, at once or after the current one has faded for some ticks.
    pub fn request(&self, ticks: Option<i64>) -> SoundRequest {
        match (self, ticks) {
            (Self::Known(music), None) => SoundOrder::Music(music.clone()).into(),
            (Self::Known(music), Some(ticks)) => {
                let music = music.clone();
                SoundOrder::ChangeMusic { music, ticks }.into()
            }
            (Self::File(file), ticks) => SoundRequest::MusicFile {
                file: file.clone(),
                ticks,
            },
        }
    }
}

/// The pieces of music that the screens play instead of those their scripts ask for.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NewMusics(BTreeMap<AskedMusic, NewMusic>);

/// A piece of music that a script asks for.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct AskedMusic {
    /// The screen.
    pub screen: DefinitionId,
    /// The number or the identifier of the music.
    pub name: String,
}

impl AskedMusic {
    /// The music that the script of a screen asks for.
    pub fn new(screen: &DefinitionId, name: &SoundName) -> Self {
        Self {
            screen: screen.clone(),
            name: name.to_string(),
        }
    }

    /// The music itself.
    pub fn sound(&self) -> SoundName {
        let named = || SoundName::Named(self.name.clone());
        self.name.parse().map_or_else(|_| named(), SoundName::Number)
    }
}

impl NewMusics {
    /// Those of the content.
    pub fn of(library: &ContentLibrary) -> Self {
        let soundtracks = library.soundtracks.values();
        let musics = soundtracks.flat_map(|soundtrack| {
            soundtrack.musics.iter().map(|(name, music)| {
                let asked = AskedMusic {
                    screen: soundtrack.screen.clone(),
                    name: name.clone(),
                };
                (asked, NewMusic::Known(music.clone()))
            })
        });
        Self(musics.collect())
    }

    /// What is played instead of a music, if it is not played itself.
    pub fn get(&self, asked: &AskedMusic) -> Option<&NewMusic> {
        self.0.get(asked)
    }

    /// Plays something else instead of a music, or the music itself.
    pub fn set(&mut self, asked: AskedMusic, music: Option<NewMusic>) {
        match music {
            Some(music) => self.0.insert(asked, music),
            None => self.0.remove(&asked),
        };
    }

    /// Plays on a screen what is played on another one, whose copy it is.
    pub fn copy(&mut self, from: &DefinitionId, to: &DefinitionId) {
        let known = self.0.iter().filter(|(asked, _)| asked.screen == *from);
        let copies: Vec<_> = known
            .map(|(asked, music)| {
                let asked = AskedMusic {
                    screen: to.clone(),
                    name: asked.name.clone(),
                };
                (asked, music.clone())
            })
            .collect();
        self.0.extend(copies);
    }

    /// What is not as in others: what is asked for, and what is played instead or nothing when it is played itself.
    pub fn changes_since<'a>(
        &'a self,
        before: &'a Self,
    ) -> impl Iterator<Item = (&'a AskedMusic, Option<&'a NewMusic>)> {
        let gone = before.0.keys().filter(|asked| !self.0.contains_key(*asked));
        let changed = self
            .0
            .iter()
            .filter(|(asked, music)| before.0.get(*asked) != Some(*music));
        gone.map(|asked| (asked, None))
            .chain(changed.map(|(asked, music)| (asked, Some(music))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_musics_that_change_are_known() {
        let asked = |screen: &str, number| {
            let screen = screen.parse().expect("a name");
            AskedMusic::new(&screen, &SoundName::Number(number))
        };
        let other = NewMusic::Known(SoundName::Number(24));
        let mut before = NewMusics::default();
        before.set(asked("garage", 6), Some(other.clone()));
        let mut after = before.clone();
        assert_eq!(after.changes_since(&before).count(), 0);
        after.set(asked("garage", 6), None);
        after.set(asked("title", 29), Some(other.clone()));
        assert_eq!(after.get(&asked("title", 29)), Some(&other));
        assert_eq!(after.get(&asked("garage", 29)), None);
        let changes: Vec<_> = after.changes_since(&before).collect();
        assert_eq!(
            changes,
            [(&asked("garage", 6), None), (&asked("title", 29), Some(&other))]
        );
    }

    #[test]
    fn a_copy_of_a_screen_plays_what_the_screen_does() {
        let [title, copy] = ["title", "copy"].map(|name| name.parse::<DefinitionId>().expect("a name"));
        let name = SoundName::Number(29);
        let other = NewMusic::Known(SoundName::Number(24));
        let mut musics = NewMusics::default();
        musics.set(AskedMusic::new(&title, &name), Some(other.clone()));
        musics.copy(&title, &copy);
        for screen in [title, copy] {
            assert_eq!(musics.get(&AskedMusic::new(&screen, &name)), Some(&other));
        }
    }
}
