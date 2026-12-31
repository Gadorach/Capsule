use std::thread;
use std::time::{Duration, Instant};

use capsule_network::account::PublicKey;
use capsule_network::fingerprint::Fingerprint;
use capsule_network::link::{LinkEnd, LinkNews, PlayerLink};
use capsule_network::service::{ServerMessage, ServerWelcome};

/// Longest time anything takes, on a computer that has much else to do.
const PATIENCE: Duration = Duration::from_secs(30);

/// The computer of a player.
pub struct TestedPlayer {
    pub key: PublicKey,
    pub link: PlayerLink,
}

pub fn fingerprint() -> Fingerprint {
    Fingerprint {
        version: "0.1.0".parse().expect("a label"),
        sources: 1,
        disc: "1a2b3c4d".parse().expect("a label"),
        content: 1,
    }
}

/// Waits for something that is worth it among what comes.
#[track_caller]
pub fn wait<News, Value>(
    mut poll: impl FnMut() -> Option<News>,
    mut wanted: impl FnMut(News) -> Option<Value>,
) -> Value {
    let start = Instant::now();
    loop {
        match poll() {
            Some(news) => {
                if let Some(value) = wanted(news) {
                    return value;
                }
            }
            None => thread::sleep(Duration::from_millis(1)),
        }
        assert!(start.elapsed() < PATIENCE, "nothing has come");
    }
}

impl TestedPlayer {
    #[track_caller]
    pub fn learn<Value>(&self, wanted: impl FnMut(LinkNews) -> Option<Value>) -> Value {
        wait(|| self.link.poll(), wanted)
    }

    /// Waits for something that the server says.
    #[track_caller]
    pub fn told<Value>(&self, wanted: impl Fn(ServerMessage) -> Option<Value>) -> Value {
        self.learn(|news| match news {
            LinkNews::Told(message) => wanted(*message),
            LinkNews::Ended(end) => panic!("{end:?}"),
            _ => None,
        })
    }

    #[track_caller]
    pub fn welcome(&self) -> ServerWelcome {
        self.told(|message| match message {
            ServerMessage::Welcome(welcome) => Some(*welcome),
            _ => None,
        })
    }

    /// Waits until the player is not online any more.
    #[track_caller]
    pub fn end(&self) -> LinkEnd {
        self.learn(|news| match news {
            LinkNews::Ended(end) => Some(end),
            _ => None,
        })
    }
}
