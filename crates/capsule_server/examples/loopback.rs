//! A short-lived Capsule server for local client tests. No relays, player
//! files, public discovery, updates, tournaments or persistent accounts.
use capsule_network::{link::PROTOCOL, service::SERVER_PROTOCOL};
use capsule_server::{
    console::ConsoleOrder,
    door::ServerDoor,
    hall::{Moment, ServerHall},
    settings::ServerSettings,
    store::ServerStore,
    update::UpdateDesk,
};
use iroh::{
    Endpoint, RelayMode,
    endpoint::{PortmapperConfig, presets},
};
use std::{
    net::Ipv4Addr,
    sync::Arc,
    time::{Duration, Instant},
};

#[tokio::main(flavor = "current_thread")]
async fn main() -> anyhow::Result<()> {
    let start = Instant::now();
    let endpoint = Endpoint::builder(presets::Minimal)
        .relay_mode(RelayMode::Disabled)
        .clear_ip_transports()
        .bind_addr((Ipv4Addr::LOCALHOST, 0))?
        .portmapper_config(PortmapperConfig::Disabled)
        .alpns(vec![SERVER_PROTOCOL.to_vec(), PROTOCOL.to_vec()])
        .bind()
        .await?;
    let addr = endpoint
        .bound_sockets()
        .into_iter()
        .find(|addr| addr.ip().is_loopback())
        .ok_or_else(|| anyhow::anyhow!("no local socket"))?;
    let folder = std::env::temp_dir().join(format!("capsule-test-{}", endpoint.id()));
    std::fs::create_dir(&folder)?;
    let hall = ServerHall::open(
        toml::from_str(ServerSettings::USUAL)?,
        ServerStore::open(&folder.join("players.redb"))?,
        Default::default(),
        Default::default(),
        &Moment::since(start),
    )?;
    let key = endpoint.id();
    let server = ServerDoor::open(hall, Arc::new(UpdateDesk::closed()), endpoint, start);
    let (send, receive) = tokio::sync::mpsc::unbounded_channel();
    let input = send.clone();
    std::thread::spawn(move || {
        let _ = std::io::stdin().read_line(&mut String::new());
        let _ = input.send(ConsoleOrder::Stop);
    });
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(180)).await;
        let _ = send.send(ConsoleOrder::Stop);
    });
    println!("{addr} {key}");
    let result = server.run(receive).await;
    std::fs::remove_dir_all(folder)?;
    Ok(result?)
}
