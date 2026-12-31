use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use anyhow::Context as _;
use capsule_network::account::PublicKey;
use capsule_network::link::{EndpointPlan, PROTOCOL, open_endpoint};
use capsule_network::meeting::MeetingPlace;
use capsule_network::service::{SERVER_PROTOCOL, SERVER_SILENCE_TIME};
use capsule_update::release::ReleaseFolder;
use capsule_update::wire::UPDATE_PROTOCOL;
use tokio::sync::mpsc::UnboundedReceiver;
use tracing::{info, warn};

use crate::console::ConsoleOrder;
use crate::door::{DoorError, ServerDoor};
use crate::hall::{Moment, ServerHall};
use crate::prize::{GivenMods, PrizeShelf};
use crate::settings::{DataFolder, UpdateSettings};
use crate::store::ServerStore;
use crate::update::{UpdateDesk, UpdateError};

/// A server that the players find.
#[derive(Debug)]
pub struct OpenServer {
    /// What proves to the players that it is the right one.
    pub key: PublicKey,
    door: ServerDoor,
}

impl OpenServer {
    /// Opens the server that keeps everything in a folder, which listens to a port if it is given one.
    ///
    /// # Errors
    /// Fails when a file or the network cannot be used.
    pub async fn open(folder: &DataFolder, port: Option<u16>) -> anyhow::Result<Self> {
        let started_at = Instant::now();
        let settings = folder.settings()?;
        let meeting = MeetingPlace::new(&settings.network.relays, &settings.network.directory);
        let meeting = meeting.context("the server cannot be found")?;
        // The players can still play together when no release can be given.
        let updates = open_updates(&folder.updates(), &settings.updates).unwrap_or_else(|error| {
            warn!("no release is given: {:#}", anyhow::Error::new(error));
            UpdateDesk::closed()
        });
        let hall = ServerHall::open(
            settings,
            ServerStore::open(&folder.store())?,
            GivenMods {
                prizes: PrizeShelf::read(&folder.prizes())?,
                gifts: PrizeShelf::read(&folder.gifts())?,
            },
            folder.tournaments()?,
            &Moment::since(started_at),
        )?;
        let endpoint = open_endpoint(EndpointPlan {
            key: folder.key()?,
            meeting: &meeting,
            protocols: &[SERVER_PROTOCOL, PROTOCOL, UPDATE_PROTOCOL],
            silence: SERVER_SILENCE_TIME,
            port,
            is_listed: true,
        });
        let endpoint = endpoint.await?;
        info!("{} accounts", hall.account_count());
        endpoint.online().await;
        Ok(Self {
            key: PublicKey::new(*endpoint.id().as_bytes()),
            door: ServerDoor::open(hall, Arc::new(updates), endpoint, started_at),
        })
    }

    /// Goes on until the owner of the server stops it.
    ///
    /// # Errors
    /// Fails when the players cannot be remembered.
    pub async fn run(self, orders: UnboundedReceiver<ConsoleOrder>) -> Result<(), DoorError> {
        self.door.run(orders).await
    }
}

/// Gives the last releases of a folder, in which nothing is left of the ones before.
fn open_updates(folder: &Path, settings: &UpdateSettings) -> Result<UpdateDesk, UpdateError> {
    let folder = ReleaseFolder::new(folder.to_owned());
    folder.tidy()?;
    UpdateDesk::open(folder, settings)
}
