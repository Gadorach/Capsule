use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::{env, fs, process};

use capsule_meeting::LocalMeeting;
use capsule_network::account::{AccountKey, PublicKey};
use capsule_network::friend::Occupation;
use capsule_network::link::{AccountChoice, LinkEntry, PlayerLink};
use capsule_network::meeting::MeetingPlace;
use capsule_network::party::MemberNote;
use capsule_network::service::ServerAddress;
use capsule_server::settings::TournamentPlan;

use super::server_program::{self, ServerProgram};
use super::tested_player::{TestedPlayer, fingerprint};

/// The password of everybody.
const PASSWORD: &str = "a password";

/// The program of the server, whose files go with it.
pub struct TestedServer {
    meeting: LocalMeeting,
    folder: PathBuf,
    program: ServerProgram,
}

impl TestedServer {
    pub fn start() -> Self {
        static STARTED: AtomicU32 = AtomicU32::new(0);
        let number = STARTED.fetch_add(1, Ordering::Relaxed);
        let folder = env::temp_dir().join(format!("capsule_server_{}_{number}", process::id()));
        let meeting = LocalMeeting::open().expect("a meeting place");
        write_files(&folder, &meeting);
        Self {
            program: ServerProgram::start(&folder),
            meeting,
            folder,
        }
    }

    /// Stops the server as its owner does, then starts it again.
    pub fn restart(&mut self) {
        self.program.stop();
        let program = ServerProgram::start(&self.folder);
        assert_eq!(program.key, self.program.key);
        self.program = program;
    }

    /// What the players know the server by.
    pub fn key(&self) -> PublicKey {
        self.program.key.parse().expect("a key")
    }

    /// Lets the computer of a player come.
    pub fn come(&self, name: &str, is_new: bool) -> TestedPlayer {
        self.come_with(name, PASSWORD, is_new)
    }

    pub fn come_with(&self, name: &str, password: &str, is_new: bool) -> TestedPlayer {
        let name = name.parse().expect("a name");
        let key = AccountKey::new(&name, &password.parse().expect("a password")).expect("a key");
        let places: [&str; 0] = [];
        let meeting = MeetingPlace::new(&[self.meeting.relay()], &self.meeting.directory());
        let public = key.public();
        let link = PlayerLink::open(LinkEntry {
            meeting: meeting.expect("a meeting place"),
            server: Some(ServerAddress::new(&self.program.key, &places).expect("a server")),
            account: AccountChoice {
                name,
                key,
                is_new,
                is_known: false,
            },
            friends: None,
            fingerprint: fingerprint(),
            occupation: Occupation {
                activity: "party".parse().expect("a label"),
                is_ready: true,
            },
            note: MemberNote::default(),
        });
        TestedPlayer {
            key: public,
            link: link.expect("a link"),
        }
    }
}

impl Drop for TestedServer {
    fn drop(&mut self) {
        // Nobody needs it any more, whether it goes or not.
        let _ = fs::remove_dir_all(&self.folder);
    }
}

fn write_files(folder: &Path, meeting: &LocalMeeting) {
    let settings = server_program::settings(meeting);
    let mut duel: TournamentPlan = toml::from_str(TournamentPlan::USUAL).expect("a tournament");
    (duel.size, duel.least, duel.prize) = (2, 2, Some("star".to_owned()));
    let files = [
        ("server.toml", toml::to_string(&settings).expect("the settings")),
        (
            "tournaments/duel.toml",
            toml::to_string(&duel).expect("a tournament"),
        ),
        (
            "prizes/star/mod.toml",
            "id = \"star\"\nname = \"Star\"\n".to_owned(),
        ),
        ("prizes/star/content/borgs/star.toml", "speed = 2\n".to_owned()),
        (
            "mods/comet/mod.toml",
            "id = \"comet\"\nname = \"Comet\"\n".to_owned(),
        ),
        ("mods/comet/content/missions/comet.toml", "place = 0\n".to_owned()),
    ];
    for (name, content) in files {
        server_program::write(folder, name, content);
    }
}
