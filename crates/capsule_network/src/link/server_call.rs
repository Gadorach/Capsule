use iroh::endpoint::{ConnectOptions, RecvStream};
use iroh::{Endpoint, EndpointAddr, EndpointId};
use tokio::time::timeout;

use super::ServerFault;
use super::frame::{read_frame, write_frame};
use super::own_endpoint::lively;
use super::server_event::ServerOpening;
use crate::message::{WireMessage as _, read, written};
use crate::service::{
    PlayerRequest, SERVER_CALL_TIME, SERVER_PROTOCOL, SERVER_SILENCE_TIME, ServerAddress, ServerMessage,
    ServerSignIn,
};

/// Asks a server to let the player in.
///
/// # Errors
/// Fails when the server is not there, or when it does not take the account.
pub async fn call(
    endpoint: Endpoint,
    address: ServerAddress,
    sign_in: ServerSignIn,
) -> Result<ServerOpening, ServerFault> {
    let opening = timeout(SERVER_CALL_TIME, open(&endpoint, &address, sign_in));
    opening.await.unwrap_or(Err(ServerFault::Silence))
}

async fn open(
    endpoint: &Endpoint,
    address: &ServerAddress,
    sign_in: ServerSignIn,
) -> Result<ServerOpening, ServerFault> {
    let id = EndpointId::from_bytes(address.key.as_bytes()).map_err(|_| ServerFault::Unknown)?;
    let places = address.places.iter().copied();
    let place = places.fold(EndpointAddr::new(id), EndpointAddr::with_ip_addr);
    let options = ConnectOptions::new().with_transport_config(lively(SERVER_SILENCE_TIME));
    let connecting = endpoint.connect_with_opts(place, SERVER_PROTOCOL, options).await;
    let connection = connecting.map_err(Box::new)?.await.map_err(Box::new)?;
    let (mut sending, mut receiving) = connection.open_bi().await?;
    let sign_in = PlayerRequest::SignIn(Box::new(sign_in));
    write_frame(&mut sending, &written(&sign_in)?).await?;
    match next(&mut receiving).await? {
        ServerMessage::Welcome(welcome) => Ok(ServerOpening {
            welcome,
            connection,
            sending,
            receiving,
        }),
        ServerMessage::TurnedAway(refusal) => Err(ServerFault::Refused(refusal)),
        _ => Err(ServerFault::OutOfPlace),
    }
}

/// The next thing that a server says.
pub async fn next(receiving: &mut RecvStream) -> Result<ServerMessage, ServerFault> {
    Ok(read(&read_frame(receiving, ServerMessage::LONGEST).await?)?)
}
