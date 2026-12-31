use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use capsule_network::link::{read_frame, write_frame};
use capsule_network::message::{WireMessage as _, read};
use capsule_network::service::SERVER_CALL_TIME;
use capsule_update::release::{FileDigest, PlatformName, ReleaseFolder, pack};
use capsule_update::wire::{MOST_WANTED, UpdateRequest, WantedFile};
use iroh::endpoint::{Connection, RecvStream, SendStream};
use tokio::sync::Semaphore;
use tokio::time::{Instant, sleep_until, timeout};
use tracing::{debug, info};

use super::UpdateError;
use super::file_pieces::FilePieces;
use crate::settings::UpdateSettings;

/// Most copies that are heard at once, the next ones being told nothing.
const MOST_CALLS: usize = 256;
/// Most things that a copy asks before it has to call again.
const MOST_REQUESTS: usize = 64;
/// Longest time a copy asks for nothing.
const LONGEST_REST: Duration = Duration::from_secs(30);
/// Longest time a copy takes to accept what it is sent next.
const LONGEST_SEND: Duration = Duration::from_secs(30);
/// Bytes of a kilobyte.
const KILOBYTE: f64 = 1000.0;

/// What gives the last releases.
#[derive(Debug)]
pub struct UpdateDesk {
    folder: ReleaseFolder,
    /// The packed list of each release.
    lists: BTreeMap<PlatformName, Vec<u8>>,
    /// Everything that can be asked for.
    files: BTreeSet<FileDigest>,
    calls: Semaphore,
    downloads: Semaphore,
    /// Most bytes that a download takes in a second.
    speed: f64,
}

impl UpdateDesk {
    /// Gives the releases of a folder.
    ///
    /// # Errors
    /// Fails when a release cannot be read, or does not have all its files.
    pub fn open(folder: ReleaseFolder, settings: &UpdateSettings) -> Result<Self, UpdateError> {
        let releases = folder.last()?;
        let (mut lists, mut files) = (BTreeMap::new(), BTreeSet::new());
        for (platform, release) in releases {
            for (name, file) in &release.files {
                let path = folder.packed(&file.digest);
                if path.metadata().map(|known| known.len()).ok() != Some(file.packed) {
                    return Err(UpdateError::Missing {
                        name: name.clone(),
                        path,
                    });
                }
                files.insert(file.digest);
            }
            info!(number = %release.number, %platform, "a release can be downloaded");
            lists.insert(platform, pack(release.written()?.as_bytes()));
        }
        Ok(Self {
            folder,
            lists,
            files,
            calls: Semaphore::new(MOST_CALLS),
            downloads: Semaphore::new(settings.downloads),
            speed: f64::from(settings.speed) * KILOBYTE,
        })
    }

    /// Gives nothing.
    #[must_use]
    pub fn closed() -> Self {
        Self {
            folder: ReleaseFolder::default(),
            lists: BTreeMap::new(),
            files: BTreeSet::new(),
            calls: Semaphore::new(MOST_CALLS),
            downloads: Semaphore::new(1),
            speed: KILOBYTE,
        }
    }

    /// Answers a copy of the game until it goes.
    pub async fn serve(&self, connection: Connection) {
        let Ok(_place) = self.calls.try_acquire() else {
            return debug!("too many copies ask for the releases");
        };
        for _ in 0..MOST_REQUESTS {
            let Ok(Ok((sending, mut receiving))) = timeout(LONGEST_REST, connection.accept_bi()).await else {
                return;
            };
            let Ok(Some(request)) = timeout(SERVER_CALL_TIME, heard(&mut receiving)).await else {
                return;
            };
            let answered = match request {
                UpdateRequest::Release(platform) => self.tell(sending, &platform).await,
                UpdateRequest::Files(wanted) => self.give(&connection, sending, &wanted).await,
            };
            if let Err(error) = answered {
                return debug!("a release does not go: {error}");
            }
        }
    }

    /// Sends the list of the last release for a kind of computer.
    async fn tell(&self, mut sending: SendStream, platform: &PlatformName) -> Result<(), UpdateError> {
        let list = self.lists.get(platform).map_or(&[][..], Vec::as_slice);
        let sent = timeout(LONGEST_SEND, write_frame(&mut sending, list)).await;
        sent.map_err(|_| UpdateError::Slow)??;
        // The copy has gone when it cannot be finished.
        let _ = sending.finish();
        Ok(())
    }

    /// Sends some files once there is a place for it.
    async fn give(
        &self,
        connection: &Connection,
        mut sending: SendStream,
        wanted: &[WantedFile],
    ) -> Result<(), UpdateError> {
        let asked: BTreeSet<_> = wanted.iter().map(|file| file.digest).collect();
        if wanted.len() > MOST_WANTED || asked.len() < wanted.len() || !asked.is_subset(&self.files) {
            return Err(UpdateError::Refused);
        }
        let _place = tokio::select! {
            place = self.downloads.acquire() => place,
            _ = connection.closed() => return Ok(()),
        };
        let mut next = Instant::now();
        for file in wanted {
            let mut pieces = FilePieces::open(&self.folder.packed(&file.digest), file.from)?;
            while let Some(piece) = pieces.next().await? {
                sleep_until(next).await;
                next = next.max(Instant::now()) + Duration::from_secs_f64(piece.len() as f64 / self.speed);
                let sent = timeout(LONGEST_SEND, sending.write_all(&piece)).await;
                sent.map_err(|_| UpdateError::Slow)??;
            }
        }
        // The copy has gone when it cannot be finished.
        let _ = sending.finish();
        Ok(())
    }
}

/// What a copy asks, unless it means nothing.
async fn heard(receiving: &mut RecvStream) -> Option<UpdateRequest> {
    let bytes = read_frame(receiving, UpdateRequest::LONGEST).await;
    let bytes = bytes
        .inspect_err(|error| debug!("a copy has gone: {error}"))
        .ok()?;
    let request = read(&bytes);
    request
        .inspect_err(|error| debug!("a copy asks for something that means nothing: {error}"))
        .ok()
}
