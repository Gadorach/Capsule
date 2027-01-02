//! Explicitly requested, disposable account on a local test server.
//! The connection check needs no disc. The two-seat test uses the local
//! game for the simulation and recording lengths, never a player profile.
use anyhow::{Context, Result, ensure};
use capsule_network::{
    account::{AccountKey, PlayerName, PublicKey},
    direct::{Channel, Direct},
    fingerprint::Fingerprint,
    message::{GuestMessage, HostMessage, PeerMessage},
    service::{PlayerRequest, SERVER_CALL_TIME, ServerMessage, ServerSignIn},
};
use std::{net::SocketAddrV4, path::Path, time::Instant};
pub mod duel;

#[cfg(vita_debugger)]
pub const TEST_ADDRESS: &str = "ux0:data/capsule/test-server.txt";

#[cfg(target_os = "vita")]
mod socket;
#[cfg(target_os = "vita")]
use socket::Socket;

#[cfg(not(target_os = "vita"))]
struct Socket(std::net::UdpSocket);
#[cfg(not(target_os = "vita"))]
impl Socket {
    fn open(addr: SocketAddrV4) -> Result<Self> {
        let socket = std::net::UdpSocket::bind(("0.0.0.0", 0))?;
        socket.connect(addr)?;
        socket.set_nonblocking(true)?;
        Ok(Self(socket))
    }
    fn receive(&self, packet: &mut [u8]) -> Result<usize> {
        match self.0.recv(packet) {
            Ok(n) => Ok(n),
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => Ok(0),
            Err(e) => Err(e.into()),
        }
    }
    fn send(&self, packet: &[u8]) -> Result<()> {
        ensure!(self.0.send(packet)? == packet.len(), "Incomplete UDP send");
        Ok(())
    }
}

#[derive(Clone, Copy)]
pub struct Server {
    addr: SocketAddrV4,
    key: PublicKey,
}
impl Server {
    #[cfg(vita_debugger)]
    pub fn requested() -> Result<Self> {
        if let Some(text) = crate::remote::take_test_server()? {
            let server = Self::parse(&text)?;
            ensure!(
                *server.addr.ip() == crate::remote::Remote::peer()?,
                "Test endpoint must be on the configured PC"
            );
            return Ok(server);
        }
        Self::read(Path::new(TEST_ADDRESS))
    }
    fn parse(text: &str) -> Result<Self> {
        let mut fields = text.split_whitespace();
        let addr: SocketAddrV4 = fields.next().context("Missing test address")?.parse()?;
        let key = fields.next().context("Missing server public key")?.parse()?;
        ensure!(
            addr.port() != 0
                && (addr.ip().is_loopback() || addr.ip().is_private())
                && fields.next().is_none(),
            "Expected a local test address and server key"
        );
        Ok(Self { addr, key })
    }
    pub fn read(path: &Path) -> Result<Self> {
        use std::io::Read;
        let mut text = String::new();
        std::fs::File::open(path)?.take(257).read_to_string(&mut text)?;
        ensure!(text.len() <= 256, "Long test address");
        Self::parse(&text)
    }
}

struct Line {
    socket: Socket,
    direct: Direct,
    addr: SocketAddrV4,
    output: Vec<u8>,
}
impl Line {
    fn tell(&mut self, message: PeerMessage) -> Result<()> {
        self.direct.tell(&message)?;
        self.flush()
    }

    fn open(server: Server, key: &AccountKey, channel: Channel) -> Result<Self> {
        let socket = Socket::open(server.addr)?;
        let direct = Direct::connect(Instant::now(), server.addr.into(), server.key, key, channel)?;
        Ok(Self {
            socket,
            direct,
            addr: server.addr,
            output: Vec::with_capacity(1500),
        })
    }
    fn flush(&mut self) -> Result<()> {
        for _ in 0..32 {
            if !self.direct.transmit(Instant::now(), &mut self.output)? {
                break;
            }
            self.socket.send(&self.output)?;
        }
        Ok(())
    }
    fn pump(&mut self) -> Result<()> {
        let mut packet = [0; 2048];
        for _ in 0..32 {
            let n = self.socket.receive(&mut packet)?;
            if n == 0 {
                break;
            }
            self.direct
                .receive(Instant::now(), self.addr.into(), &packet[..n]);
        }
        self.flush()
    }
}
impl Drop for Line {
    fn drop(&mut self) {
        self.direct.close(Instant::now());
        let _ = self.flush();
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Connect,
    SignIn,
    Ranking,
    Party,
    Gather,
    Done,
}

pub struct Check {
    server: Server,
    key: AccountKey,
    name: PlayerName,
    service: Line,
    party: Option<Line>,
    since: Instant,
    phase: Phase,
    fingerprint: Fingerprint,
}
impl Check {
    pub fn start(server: Server) -> Result<Self> {
        Self::connect(
            server,
            Fingerprint {
                version: "vita-test".parse()?,
                sources: 0,
                disc: "none".parse()?,
                content: 0,
            },
        )
    }
    fn connect(server: Server, fingerprint: Fingerprint) -> Result<Self> {
        let key = AccountKey::temporary()?;
        let name = format!("Vita{}", &key.public().to_string()[..10]).parse()?;
        let service = Line::open(server, &key, Channel::Service)?;
        Ok(Self {
            server,
            key,
            name,
            service,
            party: None,
            since: Instant::now(),
            phase: Phase::Connect,
            fingerprint,
        })
    }
    pub fn status(&self) -> &'static str {
        match self.phase {
            Phase::Connect => "Checking the server identity...",
            Phase::SignIn => "Signing in with a temporary account...",
            Phase::Ranking => "Requesting the ranking...",
            Phase::Party => "Connecting to the party service...",
            Phase::Gather => "Opening a private party...",
            Phase::Done => "Verified sign-in, ranking and private party.",
        }
    }
    /// Run a bounded amount of work so Circle remains available throughout.
    pub fn step(&mut self) -> Result<bool> {
        ensure!(self.since.elapsed() < SERVER_CALL_TIME, "Test server timed out");
        self.pump()?;
        if let Some(line) = &mut self.party {
            if self.phase == Phase::Party && line.direct.ready() {
                line.tell(PeerMessage::Guest(GuestMessage::Gather {
                    fingerprint: Box::new(self.fingerprint.clone()),
                    is_ready: false,
                    note: Default::default(),
                }))?;
                self.phase = Phase::Gather;
            }
            for _ in 0..8 {
                let Some(message) = line.direct.hear()? else { break };
                match message {
                    PeerMessage::Host(HostMessage::Here) => (),
                    PeerMessage::Host(HostMessage::Party(state)) if self.phase == Phase::Gather => {
                        ensure!(
                            state.members.len() == 1
                                && state.own == 0
                                && !state.is_public()
                                && state.members[0].key == self.key.public()
                                && state.members[0].name == self.name,
                            "Unexpected party assignment"
                        );
                        self.phase = Phase::Done;
                        return Ok(true);
                    }
                    _ => anyhow::bail!("Unexpected party message"),
                }
            }
        }
        Ok(false)
    }

    fn pump(&mut self) -> Result<()> {
        self.service.pump()?;
        if self.phase == Phase::Connect && self.service.direct.ready() {
            self.service
                .direct
                .request(&PlayerRequest::SignIn(Box::new(ServerSignIn {
                    name: self.name.clone(),
                    is_new: true,
                    is_known: false,
                    friends: None,
                })))?;
            self.phase = Phase::SignIn;
        }
        for _ in 0..8 {
            let Some(reply) = self.service.direct.reply()? else {
                break;
            };
            match reply {
                ServerMessage::Welcome(welcome) if self.phase == Phase::SignIn => {
                    ensure!(welcome.name == self.name, "Wrong account in welcome");
                    self.service.direct.request(&PlayerRequest::Rank)?;
                    self.phase = Phase::Ranking;
                }
                ServerMessage::Ranking { .. } if self.phase == Phase::Ranking => {
                    self.party = Some(Line::open(self.server, &self.key, Channel::Party)?);
                    self.phase = Phase::Party;
                }
                ServerMessage::TurnedAway(why) => anyhow::bail!("Sign-in refused: {why:?}"),
                ServerMessage::Refused(_) => anyhow::bail!("Server refused the request"),
                _ => (),
            }
        }
        if let Some(line) = &mut self.party {
            line.pump()?;
        }
        Ok(())
    }

    fn party(&mut self) -> Result<&mut Line> {
        self.party.as_mut().context("Missing party connection")
    }
}

#[cfg(not(target_os = "vita"))]
pub fn host(path: &Path) -> Result<()> {
    let mut check = Check::start(Server::read(path)?)?;
    loop {
        let before = check.phase;
        let done = check.step()?;
        if before != check.phase {
            println!("{}", check.status());
        }
        if done {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

#[test]
fn a_test_address_requires_a_local_server_and_pin() {
    let pin = "12".repeat(32);
    for address in ["192.168.1.2:4444", "127.0.0.1:12345"] {
        assert!(Server::parse(&format!("{address} {pin}")).is_ok());
        assert!(Server::parse(address).is_err());
    }
    for address in ["1.1.1.1:4444", "0.0.0.0:1111", "127.0.0.1:0", "localhost:2000"] {
        assert!(Server::parse(&format!("{address} {pin}")).is_err());
    }
}
