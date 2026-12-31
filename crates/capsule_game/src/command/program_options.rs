use capsule_audio::mixer::Levels;
use capsule_content::library::{ContentLibrary, ContentPaths};

use super::{ContentOptions, OnlineOptions, StartOptions};
use crate::interface::InterfaceTexts;
use crate::launcher::{LauncherLook, LauncherSetup};
use crate::program::{ProgramSetup, SessionLoader, SessionSource};
use crate::settings::PlayerSettings;

/// What the program starts with, given the options of the command line, without waiting for the player.
///
/// # Errors
/// Fails when the files shipped with the game or the settings cannot be used.
pub fn program_setup(
    content: &ContentOptions,
    start: &StartOptions,
    online: &OnlineOptions,
    levels: Option<Levels>,
) -> anyhow::Result<ProgramSetup> {
    let folder = content.user_folder()?;
    let settings = PlayerSettings::read(&folder.settings())?;
    let shipped = content.content_folder()?;
    let texts = ContentLibrary::shipped_texts(&shipped)?;
    Ok(ProgramSetup {
        loader: session_loader(content.clone(), start.clone()),
        disc: content.known_disc(&settings),
        title: start.first_screen()?,
        texts: InterfaceTexts::new(texts, settings.preferred_languages()),
        online: online.choice(&settings.online),
        settings,
        folder: Some(folder),
        editor: content.editor_folders()?,
        levels,
        launcher: LauncherSetup {
            is_skipped: true,
            look: LauncherLook::read(&shipped)?,
            multiplayer: ContentPaths::multiplayer_of(&shipped),
            mods: content.modification_folders()?,
            version: None,
            updates: None,
        },
    })
}

/// Makes a game of a disc with the options of the command line.
fn session_loader(content: ContentOptions, start: StartOptions) -> SessionLoader {
    SessionLoader::new(
        move |SessionSource {
                  disc,
                  settings,
                  carried,
              }| {
            let paths = ContentPaths {
                carried,
                ..content.paths(disc, &settings)?
            };
            let library = ContentLibrary::load(&paths)?;
            let mut session = start.session(library, &settings.battle)?;
            let save_files = content.user_folder()?.saves();
            session.saved = save_files.read(settings.save)?;
            session.save_files = Some(save_files);
            Ok(session)
        },
    )
}
