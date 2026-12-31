use std::sync::Arc;

use capsule_network::account::PublicKey;
use capsule_network::link::{PROTOCOL, read_frame};
use capsule_network::message::{WireMessage, read};
use capsule_network::service::{PlayerRequest, PrizeRequest, SERVER_CALL_TIME, ServerSignIn};
use capsule_update::wire::UPDATE_PROTOCOL;
use iroh::Endpoint;
use iroh::endpoint::{Connection, Incoming, RecvStream, SendStream};
use tokio::sync::Semaphore;
use tokio::sync::mpsc::Sender;
use tokio::time::timeout;
use tracing::debug;

use super::door_event::DoorEvent;
use crate::update::UpdateDesk;

/// Most connections that wait at once for who they are, the next ones waiting for their turn.
const MOST_ARRIVALS: usize = 64;

/// The player whom a connection has proved to be there.
pub fn player(connection: &Connection) -> PublicKey {
    PublicKey::new(*connection.remote_id().as_bytes())
}

/// Whoever comes in.
enum Arrival {
    /// A player, who is let into the hall or into a party.
    Player(DoorEvent),
    /// A copy of the game that asks for the last release.
    Copy(Connection),
}

/// Tells the server who comes, and has the others get the last release.
pub async fn welcome_all(endpoint: Endpoint, updates: Arc<UpdateDesk>, events: Sender<DoorEvent>) {
    let places = Arc::new(Semaphore::new(MOST_ARRIVALS));
    while let Ok(place) = Arc::clone(&places).acquire_owned().await
        && let Some(incoming) = endpoint.accept().await
    {
        let (updates, events) = (Arc::clone(&updates), events.clone());
        tokio::spawn(async move {
            let arrived = timeout(SERVER_CALL_TIME, arrival(incoming)).await;
            match arrived.ok().flatten() {
                Some(Arrival::Player(event)) => {
                    // Nobody waits for it when the server stops.
                    let _ = events.send(event).await;
                }
                Some(Arrival::Copy(connection)) => {
                    drop(place);
                    updates.serve(connection).await;
                }
                None => {}
            }
        });
    }
}

/// What a player says first.
async fn arrival(incoming: Incoming) -> Option<Arrival> {
    let connection = incoming.await;
    let connection = connection.inspect_err(|error| debug!(%error, "somebody does not come in"));
    let connection = connection.ok()?;
    if connection.alpn() == UPDATE_PROTOCOL {
        return Some(Arrival::Copy(connection));
    }
    let (sending, mut receiving) = connection.accept_bi().await.ok()?;
    if connection.alpn() == PROTOCOL {
        return Some(Arrival::Player(DoorEvent::Visited {
            connection,
            sending,
            receiving,
        }));
    }
    let request = next(&mut receiving).await?;
    let PlayerRequest::SignIn(sign_in) = request else {
        return None;
    };
    let sign_in: ServerSignIn = *sign_in;
    Some(Arrival::Player(DoorEvent::Arrived {
        sign_in,
        connection,
        sending,
        receiving,
    }))
}

/// Tells the server everything that a player asks, then that the player has gone.
pub async fn listen(connection: Connection, mut receiving: RecvStream, events: Sender<DoorEvent>) {
    let (player, line) = (player(&connection), connection.stable_id());
    while let Some(request) = next(&mut receiving).await {
        let event = DoorEvent::Asked {
            player,
            line,
            request,
        };
        if events.send(event).await.is_err() {
            return;
        }
    }
    // Nobody waits for it when the server stops.
    let _ = events.send(DoorEvent::Left { player, line }).await;
}

/// Tells the server which files a player wants, one after the other.
pub async fn hand_out(connection: Connection, events: Sender<DoorEvent>) {
    let player = player(&connection);
    while let Ok((sending, mut receiving)) = connection.accept_bi().await {
        let Ok(Some(request)) = timeout(SERVER_CALL_TIME, next::<PrizeRequest>(&mut receiving)).await else {
            return;
        };
        let event = DoorEvent::Wanted {
            player,
            request,
            sending,
        };
        if events.send(event).await.is_err() {
            return;
        }
    }
}

/// Sends the files of a prize, or nothing when the player cannot have them.
pub async fn send_files(mut sending: SendStream, files: Option<Arc<[u8]>>) {
    let written = sending.write_all(files.as_deref().unwrap_or_default()).await;
    if let Err(error) = written {
        debug!(%error, "a player does not want a prize any more");
        return;
    }
    // The player has gone when it cannot be finished.
    let _ = sending.finish();
}

/// The next thing that somebody says, unless it means nothing.
async fn next<Message: WireMessage>(receiving: &mut RecvStream) -> Option<Message> {
    let bytes = read_frame(receiving, Message::LONGEST).await;
    let bytes = bytes
        .inspect_err(|error| debug!("somebody has gone: {error}"))
        .ok()?;
    let message = read(&bytes);
    message
        .inspect_err(|error| debug!("somebody says something that means nothing: {error}"))
        .ok()
}
