use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::{env, process};

use capsule_update::placing::GameFolder;
use capsule_update::release::Release;
use tracing::{info, warn};

/// The copy of the game that the program is in, when it is one that can have a next version.
#[derive(Debug, Clone)]
pub struct OwnCopy {
    /// Its folder.
    pub folder: GameFolder,
    /// What it is.
    pub release: Release,
}

impl OwnCopy {
    /// Looks for it where the program is.
    ///
    /// What is wrong with it does not prevent the player from playing.
    pub fn find() -> Option<Self> {
        let folder = own_folder()?;
        let release = folder.release();
        let release = release.inspect_err(|error| warn!("the version of the game is not known: {error}"));
        Some(Self {
            release: release.ok()??,
            folder,
        })
    }
}

/// The program to start instead of this one, when the computer has stopped while the next version was being placed.
pub fn recovered_program() -> Option<PathBuf> {
    let folder = own_folder()?;
    match folder.recover() {
        Ok(false) => None,
        Ok(true) => {
            let release = folder.release().ok()??;
            info!(version = %release.number, "the former version is back");
            Some(folder.file(&release.program))
        }
        Err(error) => {
            warn!("the former version is not back: {:#}", anyhow::Error::from(error));
            None
        }
    }
}

/// Starts another program with what this one has been asked, which ends meanwhile.
///
/// # Errors
/// Fails when the system refuses it.
pub fn start_again(program: &Path) -> io::Result<()> {
    let asked: Vec<OsString> = env::args_os().skip(1).collect();
    info!(program = %program.display(), "starting again");
    process::Command::new(program).args(asked).spawn().map(drop)
}

fn own_folder() -> Option<GameFolder> {
    let program = env::current_exe().ok()?;
    program.parent().map(|folder| GameFolder::new(folder.to_owned()))
}
