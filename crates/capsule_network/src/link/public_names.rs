use std::time::Duration;

use iroh::Endpoint;
use tokio::sync::mpsc::Sender;
use tokio::time::timeout;
use tracing::info;

use super::peer_event::PeerEvent;
use super::sign_in::refusal;
use super::{AccountChoice, LinkEnd, LinkError};
use crate::account::PlayerName;
use crate::directory::{DirectoryError, NameDirectory, NameRecord};
use crate::hub::{Lookup, LookupAnswer};
use crate::meeting::MeetingPlace;
use crate::message::SignInRefusal;

/// Longest time a relay takes to answer the first time.
const CONNECTION_TIME: Duration = Duration::from_secs(10);
/// Time between two looks at who has the name of the player.
const WATCH_TIME: Duration = Duration::from_secs(15);
/// Time after which the directory is told again who has this name, so that it does not forget.
const RENEWAL_TIME: Duration = Duration::from_hours(1);
/// Looks that fail before the network is taken as lost, as long as nobody else is there.
const LOST_WATCHES: u32 = 3;

/// The names of the players in the public directory, which forgets those that nobody uses any more.
#[derive(Debug)]
pub struct PublicNames {
    directory: NameDirectory,
    /// What the directory is told of the player.
    record: NameRecord,
    name: PlayerName,
    watched_at: Duration,
    renewed_at: Duration,
    failed_watches: u32,
}

impl PublicNames {
    /// Takes the name of the player, unless the account cannot be used.
    pub async fn enter(
        endpoint: &Endpoint,
        meeting: &MeetingPlace,
        account: &AccountChoice,
    ) -> Result<Self, LinkEnd> {
        let unnamed = |error: DirectoryError| LinkEnd::Unreachable(error.into());
        let directory = NameDirectory::new(meeting.directory().clone(), endpoint).map_err(unnamed)?;
        let (online, record) = tokio::join!(
            timeout(CONNECTION_TIME, endpoint.online()),
            directory.find(&account.name)
        );
        online.map_err(|_| LinkEnd::Unreachable(LinkError::Silence))?;
        let former = record.map_err(unnamed)?;
        if let Some(refusal) = refusal(account, former) {
            return Err(LinkEnd::TurnedAway(refusal));
        }
        let record = NameRecord::next(account.key.public(), former);
        let written = directory.write(&account.name, record).await;
        written.map_err(unnamed)?;
        Ok(Self {
            directory,
            record,
            name: account.name.clone(),
            watched_at: Duration::ZERO,
            renewed_at: Duration::ZERO,
            failed_watches: 0,
        })
    }

    /// Asks something, whose answer is an event.
    pub fn look_up(&self, lookup: Lookup, told: Sender<PeerEvent>) {
        let directory = self.directory.clone();
        tokio::spawn(async move {
            let (Lookup::Find(name) | Lookup::Check { name, .. }) = &lookup;
            let answer = match directory.find(name).await {
                Ok(Some(record)) => LookupAnswer::Known(record.key),
                Ok(None) => LookupAnswer::Unknown,
                Err(error) => {
                    info!("the directory does not tell who somebody is: {error}");
                    LookupAnswer::Silent
                }
            };
            // Nobody waits for it when the player has gone.
            let _ = told.send(PeerEvent::Answered { lookup, answer }).await;
        });
    }

    /// Asks who has the name of the player when it is time to.
    pub fn follow_time(&mut self, now: Duration, told: &Sender<PeerEvent>) {
        if now.saturating_sub(self.watched_at) >= WATCH_TIME {
            self.watched_at = now;
            self.watch(told.clone());
        }
    }

    /// Asks who has the name of the player.
    pub fn watch(&self, told: Sender<PeerEvent>) {
        let directory = self.directory.clone();
        let name = self.name.clone();
        tokio::spawn(async move {
            let answer = directory.find(&name).await;
            // Nobody waits for it when the player has gone.
            let _ = told.send(PeerEvent::Watched(answer)).await;
        });
    }

    /// Tells once more who has the name when it is time to, or gives why the player is not online any more.
    pub fn check(
        &mut self,
        answer: Result<Option<NameRecord>, DirectoryError>,
        is_alone: bool,
        now: Duration,
    ) -> Option<LinkEnd> {
        let record = match answer {
            Ok(record) => record,
            Err(error) => {
                self.failed_watches += 1;
                let is_lost = self.failed_watches >= LOST_WATCHES && is_alone;
                return is_lost.then(|| LinkEnd::Lost(error.into()));
            }
        };
        self.failed_watches = 0;
        if record.is_some_and(|record| self.record.is_before(&record)) {
            return Some(LinkEnd::TurnedAway(SignInRefusal::UsedElsewhere));
        }
        let is_fresh = now.saturating_sub(self.renewed_at) < RENEWAL_TIME;
        if record != Some(self.record) || !is_fresh {
            self.renewed_at = now;
            let directory = self.directory.clone();
            let (name, record) = (self.name.clone(), self.record);
            tokio::spawn(async move {
                if let Err(error) = directory.write(&name, record).await {
                    info!("the directory is not told the name: {error}");
                }
            });
        }
        None
    }
}
