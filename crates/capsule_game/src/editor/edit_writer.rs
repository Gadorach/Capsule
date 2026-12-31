use std::collections::BTreeMap;
use std::path::Path;

use capsule_authoring::writing::table_text;
use capsule_content::asset::AssetReference;
use capsule_content::definition::audio::{
    RecordingDefinition, RepeatedPart, SoundName, SoundtrackDefinition,
};
use capsule_content::definition::common::{DefinitionId, ListPosition};
use capsule_content::definition::contents::ScreenContents;
use capsule_content::definition::{DefinitionKind, RepaintDefinition, RetouchDefinition};
use capsule_content::layer::DefinitionKey;
use capsule_content::library::ContentLibrary;
use capsule_content::modification::Modification;
use toml::Table;

use super::definition_folder::EntryChanges;
use super::edited_mod::definitions_of;
use super::picture_files::{copy_stem, file_identifier, identifier};
use super::screen_files::ScreenFile;
use super::{DefinitionFolder, EditDraft, EditedMod, EditorError, EditorFolders};
use crate::screen::NewMusic;
use crate::settings::write_file;

/// Folder of the pictures among the assets of a mod.
const PICTURES_FOLDER: &str = "menus";
/// Folder of the pieces of music among the assets of a mod.
const MUSICS_FOLDER: &str = "musics";
/// What the names of the retouches that are for all the screens begin with.
const EVERY_SCREEN: &str = "every_screen";

/// Writes what the editor has changed.
#[derive(Debug, Clone, Copy)]
pub struct EditWriter<'a> {
    /// What the game knows.
    pub library: &'a ContentLibrary,
    /// Where it goes.
    pub folders: &'a EditorFolders,
    /// The mod that receives the files of the player.
    pub modification: &'a EditedMod,
}

impl EditWriter<'_> {
    /// Writes what has changed since the last time: the files of the player and what the screens have besides their
    /// scripts into the mod, and the rest into the game or into the mod that adds the screen.
    ///
    /// # Errors
    /// Fails when a file cannot be read, copied or written.
    pub fn write(&self, draft: &EditDraft, saved: &EditDraft) -> Result<(), EditorError> {
        self.write_contents(draft, saved)?;
        self.write_retouches(draft, saved)?;
        self.write_pictures(draft, saved)?;
        self.write_musics(draft, saved)
    }

    fn write_contents(&self, draft: &EditDraft, saved: &EditDraft) -> Result<(), EditorError> {
        for screen in draft.changes.contents.changes_since(&saved.changes.contents) {
            let told = self.library.screens.get(screen).map(|screen| &screen.contents);
            let nothing = ScreenContents::default();
            let contents = |draft: &'_ EditDraft| {
                let changed = draft.changes.contents.get(screen).map(AsRef::as_ref);
                changed.or(told).unwrap_or(&nothing).clone()
            };
            let mut file = ScreenFile::read(&self.modification.open()?, screen)?;
            file.change_contents(&contents(saved), &contents(draft))?;
            file.write()?;
            self.come_after_those_of(screen)?;
        }
        Ok(())
    }

    /// Makes the mod come after those that say something of a screen, which would hide what it changes there.
    fn come_after_those_of(&self, screen: &DefinitionId) -> Result<(), EditorError> {
        let key = DefinitionKey {
            kind: DefinitionKind::Screen,
            id: screen.clone(),
        };
        let layers = self.library.tables.definitions().get(&key);
        let layers = layers.map_or(&[][..], |definition| &definition.layers);
        let mods = &self.library.modifications;
        let ids = mods.loaded.iter().map(|loaded| &loaded.manifest.id);
        let others = ids.filter(|id| layers.iter().any(|layer| layer == id.as_str()));
        self.modification.come_after(others, mods)
    }

    /// Where the corrections of a screen go: to the mod of the player that adds it, or to the game.
    fn corrections(&self, screen: Option<&DefinitionId>) -> Result<DefinitionFolder, EditorError> {
        let Some(screen) = screen else {
            return Ok(self.folders.game.clone());
        };
        for modification in Modification::find(&self.folders.mods)? {
            let folder = definitions_of(&modification);
            if ScreenFile::read(&folder, screen)?.is_whole() {
                return Ok(folder);
            }
        }
        Ok(self.folders.game.clone())
    }

    fn write_retouches(&self, draft: &EditDraft, saved: &EditDraft) -> Result<(), EditorError> {
        let mut files = BTreeMap::<_, EntryChanges<RetouchDefinition>>::new();
        for (piece, screen, change) in draft.changes.retouches.changes_since(&saved.changes.retouches) {
            let changes = files.entry((&piece.file, screen)).or_default();
            changes.insert(ListPosition(piece.piece), change);
        }
        for ((scene, screen), changes) in files {
            let start = screen.map_or(EVERY_SCREEN, DefinitionId::as_str);
            let id = format!("{start}_{}", file_identifier(scene));
            let new = || RetouchDefinition {
                scene: scene.clone(),
                screen: screen.cloned(),
                pieces: BTreeMap::new(),
            };
            self.corrections(screen)?.change(&id, new, changes)?;
        }
        Ok(())
    }

    fn write_pictures(&self, draft: &EditDraft, saved: &EditDraft) -> Result<(), EditorError> {
        let mut files = BTreeMap::<&AssetReference, EntryChanges<RepaintDefinition>>::new();
        for name in draft.changes.pictures.changes_since(&saved.changes.pictures) {
            let picture = draft.files.get(name);
            let picture = picture.map(|path| self.modification.keep(path, PICTURES_FOLDER, &copy_stem(name)));
            let changes = files.entry(&name.file).or_default();
            changes.insert(ListPosition(name.position), picture.transpose()?);
        }
        for (scene, changes) in files {
            let new = || RepaintDefinition {
                scene: scene.clone(),
                pictures: BTreeMap::new(),
            };
            let id = file_identifier(scene);
            self.forget(|folder| {
                let gone = changes.keys().map(|position| (*position, None));
                folder.change(&id, new, gone.collect())
            })?;
            if changes.values().any(Option::is_some) {
                self.modification.open()?.change(&id, new, changes)?;
            }
        }
        Ok(())
    }

    fn write_musics(&self, draft: &EditDraft, saved: &EditDraft) -> Result<(), EditorError> {
        for (asked, music) in draft.changes.musics.changes_since(&saved.changes.musics) {
            let new = || SoundtrackDefinition {
                screen: asked.screen.clone(),
                musics: BTreeMap::new(),
            };
            let id = asked.screen.as_str();
            let to = |music: Option<SoundName>| [(asked.name.clone(), music)].into();
            self.forget(|folder| folder.change(id, new, to(None)))?;
            match music {
                None => self.corrections(Some(&asked.screen))?.change(id, new, to(None))?,
                Some(NewMusic::Known(music)) => {
                    let folder = self.corrections(Some(&asked.screen))?;
                    folder.change(id, new, to(Some(music.clone())))?;
                }
                Some(NewMusic::File(path)) => {
                    let music = self.keep_music(path)?;
                    self.modification.open()?.change(id, new, to(Some(music)))?;
                }
            }
        }
        Ok(())
    }

    /// Adds a piece of music of the player to the mod, and gives its name.
    fn keep_music(&self, path: &Path) -> Result<SoundName, EditorError> {
        let stem = identifier(&path.file_stem().unwrap_or_default().to_string_lossy());
        let id: DefinitionId = format!("{}_{stem}", self.modification.id()).parse()?;
        let definition = RecordingDefinition {
            number: None,
            file: self.modification.keep(path, MUSICS_FOLDER, &stem)?,
            volume: 1.0,
            repeats: Some(RepeatedPart {
                start: 0.0,
                end: None,
            }),
        };
        let folder = self.modification.open()?.0.join(DefinitionKind::Music.folder());
        write_file(
            &folder.join(format!("{id}.toml")),
            &table_text("", &Table::try_from(&definition)?)?,
        )?;
        Ok(SoundName::Named(id.to_string()))
    }

    /// Changes all the mods of the player, which would hide what is told anywhere else.
    fn forget(
        &self,
        change: impl Fn(DefinitionFolder) -> Result<(), EditorError>,
    ) -> Result<(), EditorError> {
        let mut mods = Modification::find(&self.folders.mods)?.into_iter();
        mods.try_for_each(|modification| change(definitions_of(&modification)))
    }
}
