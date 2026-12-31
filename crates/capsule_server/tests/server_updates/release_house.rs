use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::{env, fs, iter, process};

use capsule_meeting::LocalMeeting;
use capsule_network::meeting::MeetingPlace;
use capsule_network::service::ServerAddress;
use capsule_server::settings::UpdateSettings;
use capsule_update::download::UpdateSource;
use capsule_update::placing::GameFolder;
use capsule_update::release::{PlatformName, Release, ReleaseFolder, ReleasePlan};

use super::server_program::{self, ServerProgram};
use super::tested_copy::TestedCopy;

/// Where the releases are in the folder of the server.
const UPDATES: &str = "server/updates";

/// A server that gives the releases of a small game, and the copies of those who play it.
pub struct ReleaseHouse {
    meeting: LocalMeeting,
    folder: PathBuf,
    program: Option<ServerProgram>,
    copies: AtomicU32,
}

impl ReleaseHouse {
    /// Makes everything ready, without starting the server.
    pub fn new(updates: UpdateSettings) -> Self {
        static MADE: AtomicU32 = AtomicU32::new(0);
        let number = MADE.fetch_add(1, Ordering::Relaxed);
        let folder = env::temp_dir().join(format!("capsule_house_{}_{number}", process::id()));
        let meeting = LocalMeeting::open().expect("a meeting place");
        let mut settings = server_program::settings(&meeting);
        settings.updates = updates;
        let settings = toml::to_string(&settings).expect("the settings");
        server_program::write(&folder, "server/server.toml", settings);
        Self {
            meeting,
            folder,
            program: None,
            copies: AtomicU32::new(0),
        }
    }

    /// Changes files of the game from which the releases are made.
    pub fn write(&self, files: &[(&str, &[u8])]) {
        for (name, content) in files {
            server_program::write(&self.game(), name, content);
        }
    }

    /// Makes a release of the game as it is.
    pub fn release(&self, number: &str) -> Release {
        let release = self.releases().add(&ReleasePlan {
            game: &self.game(),
            number: number.parse().expect("a number"),
            platform: PlatformName::own(),
            program: "capsule.exe".to_owned(),
        });
        release.expect("a release")
    }

    /// The releases of the server.
    pub fn releases(&self) -> ReleaseFolder {
        ReleaseFolder::new(self.folder.join(UPDATES))
    }

    /// The folder of the game from which the releases are made.
    pub fn game(&self) -> PathBuf {
        self.folder.join("game")
    }

    /// Starts the server, or starts it again.
    pub fn open(&mut self) {
        self.close();
        self.program = Some(ServerProgram::start(&self.folder.join("server")));
    }

    /// Stops the server.
    pub fn close(&mut self) {
        if let Some(mut program) = self.program.take() {
            program.stop();
        }
    }

    /// Gives somebody the game as it is.
    pub fn copy(&self) -> TestedCopy {
        let number = self.copies.fetch_add(1, Ordering::Relaxed);
        let folder = self.folder.join(format!("copy_{number}"));
        for entry in files(&self.game()) {
            let name = entry.strip_prefix(self.game()).expect("a file of the game");
            let content = fs::read(&entry).expect("a file");
            server_program::write(&folder, name.to_str().expect("a name"), content);
        }
        TestedCopy {
            game: GameFolder::new(folder.clone()),
            folder,
        }
    }

    /// Where the copies look for the next release.
    pub fn source(&self) -> UpdateSource {
        let program = self.program.as_ref().expect("a server that is open");
        self.source_of(&program.key)
    }

    /// Where they look when the server has some key.
    pub fn source_of(&self, key: &str) -> UpdateSource {
        let places: [&str; 0] = [];
        let meeting = MeetingPlace::new(&[self.meeting.relay()], &self.meeting.directory());
        UpdateSource {
            meeting: meeting.expect("a meeting place"),
            server: ServerAddress::new(key, &places).expect("a server"),
        }
    }
}

impl Drop for ReleaseHouse {
    fn drop(&mut self) {
        self.program = None;
        // Nobody needs it any more, whether it goes or not.
        let _ = fs::remove_dir_all(&self.folder);
    }
}

/// Every file of a folder and of those inside it.
pub fn files(folder: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(folder).expect("a folder");
    let paths = entries.map(|entry| entry.expect("a file").path());
    let mut files: Vec<_> = paths
        .flat_map(|path| if path.is_dir() { files(&path) } else { vec![path] })
        .collect();
    files.sort();
    files
}

/// Bytes that nothing makes shorter.
pub fn noise(seed: u64, count: usize) -> Vec<u8> {
    let mut state = seed | 1;
    let numbers = iter::repeat_with(|| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state.to_le_bytes()
    });
    numbers.flatten().take(count).collect()
}
