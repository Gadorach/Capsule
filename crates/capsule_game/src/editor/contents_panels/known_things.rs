use std::collections::BTreeSet;

use capsule_content::asset::AssetReference;
use capsule_content::definition::DefinitionKind;
use capsule_content::definition::audio::SoundName;
use capsule_content::definition::common::{DefinitionId, LocalisedText};
use capsule_content::definition::contents::ShownThing;
use capsule_content::library::ContentLibrary;

use super::KnownScreen;
use crate::editor::music_label::{music_label, music_name};
use crate::editor::pieces::file_label;
use crate::editor::screen_files::EMPTY_SCREEN;
use crate::interface::InterfaceTexts;

/// What the player chooses among to make a screen, each thing with what is read of it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct KnownThings {
    /// The screens, without the empty one that others are made of and those the editors use.
    pub screens: Vec<KnownScreen>,
    /// The files that the screens show.
    pub files: Vec<(AssetReference, String)>,
    /// The borgs.
    pub borgs: Vec<(DefinitionId, String)>,
    /// The ways things are written.
    pub styles: Vec<(DefinitionId, String)>,
    /// The music.
    pub musics: Vec<(SoundName, String)>,
    /// The languages of the game.
    pub languages: Vec<String>,
}

impl KnownThings {
    /// Those of everything the game knows.
    pub fn of(library: &ContentLibrary, texts: &InterfaceTexts) -> Self {
        let screens = library
            .screens
            .iter()
            .filter(|(id, screen)| id.as_str() != EMPTY_SCREEN && !screen.preview.is_tool);
        let screens = screens.map(|(id, screen)| KnownScreen {
            id: id.clone(),
            label: texts.definition(&screen.name, id).to_owned(),
            preview: screen.preview.clone(),
            follows: screen.follows.clone(),
        });
        let mut screens: Vec<_> = screens.collect();
        screens.sort_by_key(|screen| screen.label.to_lowercase());
        let files = library.screens.values().flat_map(|screen| {
            let shown = screen.contents.pieces.values();
            let shown = shown.filter_map(|piece| match &piece.shows {
                ShownThing::Piece(piece) => Some(&piece.scene),
                ShownThing::Picture(_)
                | ShownThing::Text { .. }
                | ShownThing::Ring(_)
                | ShownThing::Borg { .. } => None,
            });
            screen.scenes.values().chain(shown)
        });
        let files: BTreeSet<_> = files.collect();
        let borgs = library.own_borgs();
        let borgs = borgs.filter(|(id, _)| !library.is_carried(DefinitionKind::Borg, id));
        let borgs = borgs.map(|(id, borg)| (id.clone(), texts.definition(&borg.name, id).to_owned()));
        let mut borgs: Vec<_> = borgs.collect();
        borgs.sort_by_key(|(_, label)| label.to_lowercase());
        let musics = library.musics.iter();
        let musics = musics.map(|(id, music)| (music_name(id, music), music_label(id, music)));
        let mut musics: Vec<_> = musics.collect();
        musics.sort_by(|(first, _), (second, _)| first.cmp(second));
        let styles = library.letterings.keys();
        Self {
            screens,
            files: files
                .into_iter()
                .map(|file| (file.clone(), file_label(file)))
                .collect(),
            borgs,
            styles: styles.map(|id| (id.clone(), id.to_string())).collect(),
            musics,
            languages: languages(library.texts.values().flat_map(|texts| texts.0.values())),
        }
    }

    /// A screen.
    pub fn screen(&self, id: &DefinitionId) -> Option<&KnownScreen> {
        self.screens.iter().find(|screen| screen.id == *id)
    }
}

/// The languages in which something is written.
fn languages<'a>(texts: impl Iterator<Item = &'a LocalisedText>) -> Vec<String> {
    let languages: BTreeSet<_> = texts.flat_map(|text| text.0.keys()).collect();
    languages.into_iter().cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_languages_are_those_in_which_something_is_written() {
        let text = |language: &str| LocalisedText([(language.to_owned(), "x".to_owned())].into());
        let texts = [text("ja"), text("en"), text("ja")];
        assert_eq!(languages(texts.iter()), ["en", "ja"]);
    }
}
