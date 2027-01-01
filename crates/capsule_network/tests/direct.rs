//! Check the socket-independent client against the actual desktop Iroh endpoint.
use capsule_network::{
    account::{AccountKey, PublicKey},
    direct::{Channel, Direct, Error},
    link::{PROTOCOL, read_frame},
    message::{
        self, GuestMessage, GuestUpdate, HostMessage, HostUpdate, PeerMessage, PeerUpdate, WireMessage,
    },
};
use iroh::{
    Endpoint, RelayMode,
    endpoint::{PortmapperConfig, presets},
};
use std::{
    net::Ipv4Addr,
    time::{Duration, Instant},
};
use tokio::{net::UdpSocket, time::timeout};

async fn endpoint() -> Endpoint {
    Endpoint::builder(presets::Minimal)
        .clear_ip_transports()
        .bind_addr((Ipv4Addr::LOCALHOST, 0))
        .unwrap()
        .portmapper_config(PortmapperConfig::Disabled)
        .relay_mode(RelayMode::Disabled)
        .alpns(vec![PROTOCOL.to_vec()])
        .bind()
        .await
        .unwrap()
}

async fn client(server: &Endpoint, pin: PublicKey, own: &AccountKey) -> Result<(), Error> {
    let addr = server.bound_sockets()[0];
    let socket = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let mut client = Direct::connect(Instant::now(), addr, pin, own, Channel::Party)?;
    let ready = PeerMessage::Guest(GuestMessage::Ready(true));
    assert!(matches!(client.tell(&ready), Err(Error::Busy)));
    let mut packet = [0; 2048];
    let mut out = Vec::new();
    let mut sent = false;
    let mut messages = Vec::new();
    let mut received = false;
    loop {
        while client.transmit(Instant::now(), &mut out)? {
            socket.send_to(&out, addr).await.unwrap();
        }
        if client.ready() && !sent {
            assert_eq!(pin.as_bytes(), server.id().as_bytes());
            client.tell(&ready)?;
            client.play(&PeerUpdate::Guest(GuestUpdate::default()))?;
            sent = true;
            continue;
        }
        while let Some(message) = client.hear()? {
            messages.push(message);
        }
        if let Some(update) = client.update()? {
            assert_eq!(update, PeerUpdate::Host(HostUpdate::default()));
            received = true;
        }
        if messages.len() >= 2 && received {
            assert_eq!(
                messages,
                [
                    PeerMessage::Host(HostMessage::Here),
                    PeerMessage::Host(HostMessage::Over)
                ]
            );
            client.close(Instant::now());
            while client.transmit(Instant::now(), &mut out)? {
                socket.send_to(&out, addr).await.unwrap();
            }
            return Ok(());
        }
        let wait = client.timeout().map_or(Duration::from_secs(1), |t| {
            t.saturating_duration_since(Instant::now())
        });
        if let Ok(Ok((n, from))) = timeout(wait, socket.recv_from(&mut packet)).await {
            client.receive(Instant::now(), from, &packet[..n]);
        }
    }
}

#[tokio::test]
async fn authenticated_frames_and_datagrams_work_both_ways() {
    let server = endpoint().await;
    let key = PublicKey::new(*server.id().as_bytes());
    let own = AccountKey::temporary().unwrap();
    let accept = async {
        let connection = server.accept().await.unwrap().await.unwrap();
        assert_eq!(connection.remote_id().as_bytes(), own.public().as_bytes());
        assert_eq!(connection.alpn(), PROTOCOL);
        let (mut tx, mut rx) = connection.accept_bi().await.unwrap();
        let body = read_frame(&mut rx, PeerMessage::LONGEST).await.unwrap();
        assert_eq!(
            message::read::<PeerMessage>(&body).unwrap(),
            PeerMessage::Guest(GuestMessage::Ready(true))
        );
        let packet = connection.read_datagram().await.unwrap();
        assert_eq!(
            message::read::<PeerUpdate>(&packet).unwrap(),
            PeerUpdate::Guest(GuestUpdate::default())
        );
        let first = PeerMessage::Host(HostMessage::Here).framed().unwrap();
        let second = PeerMessage::Host(HostMessage::Over).framed().unwrap();
        tx.write_all(&first[..2]).await.unwrap();
        connection
            .send_datagram(
                message::written(&PeerUpdate::Host(HostUpdate::default()))
                    .unwrap()
                    .into(),
            )
            .unwrap();
        tokio::task::yield_now().await;
        tx.write_all(&[&first[2..], &second].concat()).await.unwrap();
        connection.closed().await
    };
    timeout(Duration::from_secs(6), async {
        let (_, result) = tokio::join!(accept, client(&server, key, &own));
        result.unwrap();
    })
    .await
    .unwrap();
    server.close().await;
}

#[tokio::test]
async fn an_unexpected_server_cannot_receive_application_data() {
    let server = endpoint().await;
    let key = AccountKey::temporary().unwrap();
    let wrong = AccountKey::temporary().unwrap().public();
    timeout(Duration::from_secs(6), async {
        let accept = async {
            assert!(server.accept().await.unwrap().await.is_err());
            std::future::pending::<()>().await
        };
        tokio::select! {
            result = client(&server, wrong, &key) => assert!(matches!(result, Err(Error::Lost(_)))),
            _ = accept => unreachable!(),
        }
    })
    .await
    .unwrap();
    server.close().await;
}
