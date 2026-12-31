use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::channel;
use std::thread::{self, JoinHandle};
use std::{env, fs, process};

use capsule_content::definition::ServiceServer;
use capsule_network::account::PlayerName;
use capsule_server::command::OpenServer;
use capsule_server::console::ConsoleOrder;
use capsule_server::settings::{DataFolder, ServerSettings, TournamentPlan};
use tokio::runtime;
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};

use super::tested_meeting::TestedMeeting;
use crate::settings::OnlineSettings;
use crate::tested_prize;

/// A server that keeps the accounts of the players of a test, and where they find it.
pub struct TestedServer {
    choice: OnlineSettings,
    folder: PathBuf,
    orders: UnboundedSender<ConsoleOrder>,
    /// Taken away once the server has stopped.
    thread: Option<JoinHandle<()>>,
}

impl TestedServer {
    /// A server that knows nobody, whose battles last a few seconds and whose tournament is for two players, who play for a prize.
    pub fn new(name: &str, meeting: &TestedMeeting, seconds: u32) -> Self {
        Self::giving(name, meeting, seconds, &BTreeMap::new())
    }

    /// The same server, which gives everybody a mod that has its name and some files.
    pub fn giving(
        name: &str,
        meeting: &TestedMeeting,
        seconds: u32,
        gift: &BTreeMap<String, Vec<u8>>,
    ) -> Self {
        let folder = env::temp_dir().join(format!("capsule_game_server_{}_{name}", process::id()));
        write_files(&folder, meeting.choice(), seconds);
        for (file, content) in gift {
            write_file(&folder.join("mods").join(name).join(file), content);
        }
        let (orders, heard) = unbounded_channel();
        let (told, opened) = channel();
        let data = DataFolder::open(folder.clone()).expect("the folder of the server");
        let thread = thread::spawn(move || {
            let runtime = runtime::Builder::new_current_thread().enable_all().build();
            runtime.expect("a runtime").block_on(async {
                let server = OpenServer::open(&data, None).await.expect("a server");
                told.send(server.key.to_string()).expect("a test that waits");
                server.run(heard).await.expect("a server that goes on");
            });
        });
        let key = opened.recv().expect("the key of the server");
        Self {
            choice: OnlineSettings {
                server: Some(ServiceServer {
                    key,
                    places: Vec::new(),
                }),
                ..meeting.choice().clone()
            },
            folder,
            orders,
            thread: Some(thread),
        }
    }

    /// What the players choose to come to it.
    pub const fn choice(&self) -> &OnlineSettings {
        &self.choice
    }

    /// Gives its prize to a player.
    pub fn give_prize(&self, player: PlayerName) {
        let order = ConsoleOrder::Give {
            prize: tested_prize::MOD.to_owned(),
            name: player,
        };
        self.orders.send(order).expect("a server that goes on");
    }
}

impl Drop for TestedServer {
    fn drop(&mut self) {
        // It may be over already, which the test has seen.
        let _ = self.orders.send(ConsoleOrder::Stop);
        let _ = self.thread.take().map(JoinHandle::join);
        // Nobody needs it any more, whether it goes or not.
        let _ = fs::remove_dir_all(&self.folder);
    }
}

fn write_files(folder: &Path, choice: &OnlineSettings, seconds: u32) {
    let mut settings: ServerSettings = toml::from_str(ServerSettings::USUAL).expect("the usual settings");
    settings.network.relays = choice.relays.clone().expect("the relays of the test");
    settings.network.directory = choice.directory.clone().expect("the directory of the test");
    settings.ranking.rules.seconds = seconds;
    let mut duel: TournamentPlan = toml::from_str(TournamentPlan::USUAL).expect("a tournament");
    (duel.size, duel.least, duel.prize) = (2, 2, Some(tested_prize::MOD.to_owned()));
    duel.rules.seconds = seconds;
    let written = [
        (
            "server.toml".to_owned(),
            toml::to_string(&settings).expect("the settings"),
        ),
        (
            "tournaments/duel.toml".to_owned(),
            toml::to_string(&duel).expect("a tournament"),
        ),
    ];
    let prize = tested_prize::FILES
        .map(|(name, content)| (format!("prizes/{}/{name}", tested_prize::MOD), content.to_owned()));
    for (name, content) in written.into_iter().chain(prize) {
        write_file(&folder.join(name), content.as_bytes());
    }
}

fn write_file(path: &Path, content: &[u8]) {
    fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
    fs::write(path, content).expect("a file");
}
