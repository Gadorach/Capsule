use std::error::Error;
use std::iter;
use std::time::Duration;

use argon2::Argon2;
use iroh::address_lookup::{self, PkarrError, PkarrRelayClient};
use iroh::{Endpoint, SecretKey};
use iroh_dns::pkarr::{SignedPacket, SignedPacketBuildError};
use tokio::task::JoinError;
use url::Url;

use super::NameRecord;
use crate::account::PlayerName;

/// Bytes of the key a name is found with.
const KEY_BYTES: usize = 32;
/// What comes before a name, so that its key is of no use elsewhere.
const KEY_PURPOSE: &[u8] = b"capsule player name: ";
/// Where the record of a name is among those of its key.
const RECORD: &str = "_player";
/// Seconds a record may be remembered elsewhere than in the directory.
const LIFETIME: u32 = 30;
/// Longest time the directory takes to answer.
const ANSWER_TIME: Duration = Duration::from_secs(8);
/// What the directory answers when it knows nothing.
const UNKNOWN: u16 = 404;

/// The names of the players, each of which leads to who has it.
///
/// A record is kept under a key that comes from the name alone, so that anybody finds it.
/// The first player who takes a name has it as long as the directory remembers them.
#[derive(Debug, Clone)]
pub struct NameDirectory {
    client: PkarrRelayClient,
}

/// The directory cannot be used.
#[derive(Debug, thiserror::Error)]
pub enum DirectoryError {
    /// Nothing leads to the directory.
    #[error("the network cannot be used to reach the directory")]
    Endpoint(#[source] iroh::endpoint::EndpointError),
    /// A name gives no key.
    #[error("the name gives no key")]
    Derivation(#[source] argon2::Error),
    /// The key of a name is not made to the end.
    #[error("the key of the name is not made")]
    Stopped(#[source] JoinError),
    /// The directory does not tell who has a name.
    #[error("the directory does not tell who has a name")]
    Unread(#[source] address_lookup::Error),
    /// A record cannot be made.
    #[error("the record of a name cannot be made")]
    Record(#[source] SignedPacketBuildError),
    /// The directory does not take a record.
    #[error("the directory does not take a record")]
    Unwritten(#[source] PkarrError),
    /// The directory does not answer.
    #[error("the directory does not answer")]
    Silence,
}

impl NameDirectory {
    /// The directory at an address, which is reached as the other computers are.
    ///
    /// # Errors
    /// Fails when the network cannot be used.
    pub fn new(address: Url, endpoint: &Endpoint) -> Result<Self, DirectoryError> {
        let resolver = endpoint.dns_resolver().map_err(DirectoryError::Endpoint)?;
        let client = PkarrRelayClient::new(address, endpoint.tls_config().clone(), resolver.clone());
        Ok(Self { client })
    }

    /// Who has a name, if anybody has.
    ///
    /// # Errors
    /// Fails when the directory does not answer.
    pub async fn find(&self, name: &PlayerName) -> Result<Option<NameRecord>, DirectoryError> {
        let key = made_key(name).await?;
        let answer = tokio::time::timeout(ANSWER_TIME, self.client.resolve(key.public()));
        let packet = match answer.await.map_err(|_| DirectoryError::Silence)? {
            Ok(packet) => packet,
            Err(error) if is_unknown(&error) => return Ok(None),
            Err(error) => return Err(DirectoryError::Unread(error)),
        };
        let records = packet.txt_records(RECORD);
        // Anybody can write anything there.
        Ok(records.iter().find_map(|record| record.parse().ok()))
    }

    /// Writes who has a name.
    ///
    /// # Errors
    /// Fails when the directory does not take it.
    pub async fn write(&self, name: &PlayerName, record: NameRecord) -> Result<(), DirectoryError> {
        let packet =
            SignedPacket::from_txt_strings(&made_key(name).await?, RECORD, [record.to_string()], LIFETIME);
        let packet = packet.map_err(DirectoryError::Record)?;
        let answer = tokio::time::timeout(ANSWER_TIME, self.client.publish(&packet));
        let answer = answer.await.map_err(|_| DirectoryError::Silence)?;
        answer.map_err(DirectoryError::Unwritten)
    }
}

/// The key of a name, which another thread makes so that everything else goes on meanwhile.
async fn made_key(name: &PlayerName) -> Result<SecretKey, DirectoryError> {
    let name = name.clone();
    let made = tokio::task::spawn_blocking(move || key(&name)).await;
    made.map_err(DirectoryError::Stopped)?
}

/// The key of a name, whatever the case of its letters is.
fn key(name: &PlayerName) -> Result<SecretKey, DirectoryError> {
    let mut key = [0; KEY_BYTES];
    Argon2::default()
        .hash_password_into(name.folded().as_bytes(), KEY_PURPOSE, &mut key)
        .map_err(DirectoryError::Derivation)?;
    Ok(SecretKey::from_bytes(&key))
}

/// Whether the directory has answered that it knows nothing.
fn is_unknown(error: &address_lookup::Error) -> bool {
    let first = error as &dyn Error;
    let mut errors = iter::successors(Some(first), |&error| error.source());
    let answer = errors.find_map(|error| error.downcast_ref::<PkarrError>());
    matches!(answer, Some(PkarrError::HttpRequest { status, .. }) if status.as_u16() == UNKNOWN)
}
