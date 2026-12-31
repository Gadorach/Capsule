use std::io::Write as _;
use std::time::Duration;

use capsule_network::link::{read_frame, write_frame};
use capsule_network::message::written;
use capsule_network::service::ServerAddress;
use iroh::endpoint::{Connection, RecvStream};
use iroh::{Endpoint, EndpointAddr, EndpointId};
use tokio::time::timeout;

use super::needed_file::unkept;
use super::{NeededFile, UpdateFault};
use crate::placing::{GameFolder, UpdateLock};
use crate::release::{PlatformName, Release, unpack};
use crate::wire::{LONGEST_LIST, LONGEST_PACKED_LIST, MOST_WANTED, UPDATE_PROTOCOL, UpdateRequest};

/// Longest time the server takes to answer, but for the files.
const CALL_TIME: Duration = Duration::from_secs(10);
/// Most bytes that are taken at once from what comes.
const MOUTHFUL: usize = 64 * 1024;

/// A call to the server that gives the releases.
#[derive(Debug)]
pub struct UpdateCall(Connection);

impl UpdateCall {
    /// Calls the server.
    ///
    /// # Errors
    /// Fails when it does not answer.
    pub async fn open(endpoint: &Endpoint, server: &ServerAddress) -> Result<Self, UpdateFault> {
        let id = EndpointId::from_bytes(server.key.as_bytes()).map_err(|_| UpdateFault::Unknown)?;
        let places = server.places.iter().copied();
        let place = places.fold(EndpointAddr::new(id), EndpointAddr::with_ip_addr);
        let connected = timeout(CALL_TIME, endpoint.connect(place, UPDATE_PROTOCOL)).await;
        let connection = connected.map_err(|_| UpdateFault::Silence)?;
        Ok(Self(connection.map_err(Box::new)?))
    }

    /// The last release for a kind of computer, if there is one.
    ///
    /// # Errors
    /// Fails when the server does not answer, or gives something else than a release.
    pub async fn release(&self, platform: PlatformName) -> Result<Option<Release>, UpdateFault> {
        let asked = async {
            let mut receiving = self.ask(&UpdateRequest::Release(platform)).await?;
            Ok::<_, UpdateFault>(read_frame(&mut receiving, LONGEST_PACKED_LIST).await?)
        };
        let packed = timeout(CALL_TIME, asked).await;
        let packed = packed.map_err(|_| UpdateFault::Silence)??;
        if packed.is_empty() {
            return Ok(None);
        }
        let text = String::from_utf8(unpack(&packed, LONGEST_LIST)?)?;
        Ok(Some(Release::read(&text)?))
    }

    /// Downloads some files, which wait in the folder of the game once they are checked.
    ///
    /// The number of bytes is told each time some of them come.
    /// What has come stays there when the rest does not, for the next time to go on from it.
    ///
    /// # Errors
    /// Fails when a file does not come, is not the right one or cannot be kept.
    pub async fn fetch(
        &self,
        game: &GameFolder,
        _lock: &UpdateLock,
        needed: &[NeededFile],
        mut came: impl FnMut(u64),
    ) -> Result<(), UpdateFault> {
        for some in needed.chunks(MOST_WANTED) {
            let wanted = some.iter().map(NeededFile::wanted).collect();
            let mut receiving = self.ask(&UpdateRequest::Files(wanted)).await?;
            for file in some {
                take(&mut receiving, game, file, &mut came).await?;
            }
        }
        Ok(())
    }

    async fn ask(&self, request: &UpdateRequest) -> Result<RecvStream, UpdateFault> {
        let (mut sending, receiving) = self.0.open_bi().await?;
        write_frame(&mut sending, &written(request)?).await?;
        Ok(receiving)
    }
}

/// Takes the bytes of a file, which come before those of the next one.
async fn take(
    receiving: &mut RecvStream,
    game: &GameFolder,
    file: &NeededFile,
    came: &mut impl FnMut(u64),
) -> Result<(), UpdateFault> {
    let mut part = file.open(game)?;
    let mut left = file.left();
    let mut mouthful = vec![0; MOUTHFUL];
    while left > 0 {
        let most = usize::try_from(left).map_or(MOUTHFUL, |left| left.min(MOUTHFUL));
        let count = receiving.read(&mut mouthful[..most]).await?;
        let count = count.ok_or(UpdateFault::Short)?;
        let kept = part.write_all(&mouthful[..count]);
        kept.map_err(unkept(game.part(&file.file.digest)))?;
        left -= count as u64;
        came(count as u64);
    }
    drop(part);
    file.finish(game)
}
