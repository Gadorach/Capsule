//! The program of the server, as the tests start it.

use std::fs;
use std::io::{BufRead as _, BufReader, Write as _};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread;

use capsule_meeting::LocalMeeting;
use capsule_server::settings::ServerSettings;

/// What the server writes before its key once players can come.
const READY: &str = "its key is ";

/// The program while it runs, which stops with the test.
pub struct ServerProgram {
    program: Child,
    /// What the players know the server by.
    pub key: String,
}

impl ServerProgram {
    /// Starts it, and waits until players can come.
    pub fn start(folder: &Path) -> Self {
        let mut program = Command::new(env!("CARGO_BIN_EXE_capsule-server"))
            .env("CAPSULE_SERVER_DATA", folder)
            .env("NO_COLOR", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("the server");
        let mut lines = BufReader::new(program.stdout.take().expect("what it writes")).lines();
        let key = lines.by_ref().find_map(|line| {
            let line = line.expect("a line");
            let (_, key) = line.split_once(READY)?;
            Some(key.to_owned())
        });
        // What it writes afterwards is of no use, but somebody has to read it.
        thread::spawn(move || lines.map_while(Result::ok).for_each(drop));
        Self {
            program,
            key: key.expect("a server that is ready"),
        }
    }

    /// Stops it as its owner does.
    pub fn stop(&mut self) {
        let console = self.program.stdin.as_mut().expect("a console");
        writeln!(console, "stop").expect("an order");
        assert!(self.program.wait().expect("the end of the server").success());
    }
}

impl Drop for ServerProgram {
    fn drop(&mut self) {
        // It may be over already.
        let _ = self.program.kill();
        let _ = self.program.wait();
    }
}

/// The usual settings, but for the meeting place, which is on this computer.
pub fn settings(meeting: &LocalMeeting) -> ServerSettings {
    let mut settings: ServerSettings = toml::from_str(ServerSettings::USUAL).expect("the usual settings");
    settings.network.relays = vec![meeting.relay()];
    settings.network.directory = meeting.directory();
    settings
}

/// Writes a file of the server, in a folder that is made if it is not there.
pub fn write(folder: &Path, name: &str, content: impl AsRef<[u8]>) {
    let path = folder.join(name);
    fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
    fs::write(path, content).expect("a file");
}
