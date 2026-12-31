use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::{env, fs, process};

use capsule_meeting::LocalMeeting;

use crate::settings::OnlineSettings;

/// Where the players of the tests find each other, which only this computer finds.
pub struct TestedMeeting {
    /// What serves it, as long as it is there.
    _served: LocalMeeting,
    choice: OnlineSettings,
    folder: PathBuf,
}

impl TestedMeeting {
    /// A place that knows nobody.
    pub fn new() -> Self {
        static OPENED: AtomicU32 = AtomicU32::new(0);
        let number = OPENED.fetch_add(1, Ordering::Relaxed);
        let folder = env::temp_dir().join(format!("capsule_meeting_{}_{number}", process::id()));
        let served = LocalMeeting::open().expect("a meeting place");
        Self {
            choice: OnlineSettings {
                relays: Some(vec![served.relay()]),
                directory: Some(served.directory()),
                server: None,
            },
            _served: served,
            folder,
        }
    }

    /// What the players choose to come to it.
    pub const fn choice(&self) -> &OnlineSettings {
        &self.choice
    }

    /// A folder of the test for the computers that need one.
    pub fn folder(&self, name: &str) -> PathBuf {
        self.folder.join(name)
    }
}

impl Drop for TestedMeeting {
    fn drop(&mut self) {
        // Nobody needs it any more, whether it goes or not.
        let _ = fs::remove_dir_all(&self.folder);
    }
}
