//! A single, pinned direct connection to a Capsule server. The caller owns
//! the UDP socket; no relay discovery, port mapping or async runtime.
mod tls;
pub(crate) use tls::random;

use crate::{
    account::{AccountKey, PublicKey},
    message::{self, PeerMessage, PeerUpdate, WireMessage},
    service::{PlayerRequest, SERVER_PROTOCOL, SERVER_SILENCE_TIME, ServerMessage},
};
use bytes::{Buf, Bytes, BytesMut};
use noq_proto::{
    Connection, ConnectionHandle, DatagramEvent, Dir, Endpoint, Event, FourTuple, StreamId, VarInt,
};
use std::{
    net::SocketAddr,
    num::NonZeroUsize,
    sync::Arc,
    time::{Duration, Instant},
};

/// The two independent connections a desktop client makes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    /// Accounts, friends, contests and ranking.
    Service,
    /// Party messages on a reliable stream, inputs in QUIC datagrams.
    Party,
}

impl Channel {
    fn protocol(self) -> &'static [u8] {
        match self {
            Self::Service => SERVER_PROTOCOL,
            Self::Party => message::PEER_PROTOCOL,
        }
    }
}

/// Why a direct connection could not proceed.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Unusable TLS settings.
    #[error("TLS configuration: {0}")]
    Tls(#[from] noq_proto::rustls::Error),
    /// A cipher or protocol required by Capsule was unavailable.
    #[error("unsupported QUIC configuration or protocol")]
    Configuration,
    /// The connection could not be started.
    #[error("QUIC connection: {0}")]
    Connect(#[from] noq_proto::ConnectError),
    /// The connection closed or authentication failed.
    #[error("connection lost: {0}")]
    Lost(#[from] noq_proto::ConnectionError),
    /// The application stream ended.
    #[error("closed Capsule stream")]
    Closed,
    /// This message belongs on a different channel.
    #[error("wrong Capsule channel")]
    Channel,
    /// Wait for the handshake or the previous write to finish.
    #[error("connection not ready to send")]
    Busy,
    /// Invalid or oversized application data.
    #[error("Capsule message: {0}")]
    Message(#[from] message::MessageError),
    /// The input could not be sent as a QUIC datagram.
    #[error("Capsule datagram: {0}")]
    Datagram(#[from] noq_proto::SendDatagramError),
}

/// Drive `transmit` until it returns false, feed it UDP packets with
/// `receive`, and service it again by `timeout` even if the socket is idle.
/// Discard the connection on a protocol error.
pub struct Direct {
    endpoint: Endpoint,
    handle: ConnectionHandle,
    connection: Box<Connection>,
    channel: Channel,
    remote: SocketAddr,
    stream: Option<StreamId>,
    writing: Bytes,
    reading: Vec<u8>,
}

impl Direct {
    /// Start a TLS 1.3 connection. The server key must come from trusted
    /// configuration, independently of the address or incoming packets.
    pub fn connect(
        now: Instant,
        remote: SocketAddr,
        server: PublicKey,
        own: &AccountKey,
        channel: Channel,
    ) -> Result<Self, Error> {
        let mut endpoint = Endpoint::new(Arc::new(Default::default()), None, false);
        let mut config =
            noq_proto::ClientConfig::new(Arc::new(tls::config(own, server, channel.protocol())?));
        let mut transport = noq_proto::TransportConfig::default();
        transport
            .max_concurrent_bidi_streams(0u32.into())
            .max_concurrent_uni_streams(0u32.into())
            .stream_receive_window(262144u32.into())
            .receive_window(262144u32.into())
            .send_window(262144)
            .datagram_receive_buffer_size(Some(65536))
            .datagram_send_buffer_size(65536)
            .mtu_discovery_config(None)
            .keep_alive_interval(Some(Duration::from_secs(2)))
            .max_idle_timeout(Some(VarInt::from_u32(SERVER_SILENCE_TIME).into()));
        config.transport_config(Arc::new(transport));
        // SNI and resumption are disabled. The TLS verifier checks the
        // supplied public key, never this local label or an address.
        let (handle, connection) = endpoint.connect(now, config, remote, "capsule.invalid")?;
        Ok(Self {
            endpoint,
            handle,
            connection: Box::new(connection),
            channel,
            remote,
            stream: None,
            writing: Bytes::new(),
            reading: Vec::new(),
        })
    }

    /// The next protocol timer, if any.
    pub fn timeout(&self) -> Option<Instant> {
        self.connection.poll_timeout()
    }

    /// Feed one incoming UDP payload from the configured socket.
    pub fn receive(&mut self, now: Instant, from: SocketAddr, packet: &[u8]) {
        if from != self.remote || packet.len() > 65535 {
            return;
        }
        let path = FourTuple::new(from, None);
        if let Some(DatagramEvent::ConnectionEvent(id, event)) =
            self.endpoint
                .handle(now, path, None, BytesMut::from(packet), &mut Vec::new())
            && id == self.handle
        {
            self.connection.handle_event(event);
        }
    }

    /// Advance timers and prepare at most one UDP packet to the pinned
    /// address, replacing the previous contents of `out`.
    pub fn transmit(&mut self, now: Instant, out: &mut Vec<u8>) -> Result<bool, Error> {
        out.clear();
        if self.timeout().is_some_and(|deadline| now >= deadline) {
            self.connection.handle_timeout(now);
        }
        while let Some(event) = self.connection.poll_endpoint_events() {
            if let Some(reply) = self.endpoint.handle_event(self.handle, event) {
                self.connection.handle_event(reply);
            }
        }
        while let Some(event) = self.connection.poll() {
            match event {
                Event::Connected => {
                    let negotiated = self
                        .connection
                        .crypto_session()
                        .handshake_data()
                        .and_then(|data| data.downcast::<noq_proto::crypto::rustls::HandshakeData>().ok())
                        .and_then(|data| data.protocol);
                    if negotiated.as_deref() != Some(self.channel.protocol()) {
                        return Err(Error::Configuration);
                    }
                    self.stream = Some(self.connection.streams().open(Dir::Bi).ok_or(Error::Closed)?);
                }
                Event::ConnectionLost { reason } => return Err(reason.into()),
                _ => {}
            }
        }
        if let Some(id) = self.stream
            && !self.writing.is_empty()
        {
            match self.connection.send_stream(id).write(&self.writing) {
                Ok(n) => self.writing.advance(n),
                Err(noq_proto::WriteError::Blocked) => (),
                Err(_) => return Err(Error::Closed),
            }
        }
        let Some(packet) = self.connection.poll_transmit(now, NonZeroUsize::MIN, out) else {
            return Ok(false);
        };
        if packet.destination != self.remote || packet.size != out.len() {
            return Err(Error::Configuration);
        }
        Ok(true)
    }

    /// Only true once authenticated and the previous frame has been accepted.
    pub fn ready(&self) -> bool {
        self.stream.is_some() && self.writing.is_empty() && !self.connection.is_closed()
    }

    /// Queue one account or ranking request.
    pub fn request(&mut self, request: &PlayerRequest) -> Result<(), Error> {
        if self.channel != Channel::Service {
            return Err(Error::Channel);
        }
        if !self.ready() {
            return Err(Error::Busy);
        }
        let body = message::written(request)?;
        let mut frame = (body.len() as u32).to_le_bytes().to_vec();
        frame.extend(body);
        self.writing = frame.into();
        Ok(())
    }

    /// Queue one reliable party message.
    pub fn tell(&mut self, message: &PeerMessage) -> Result<(), Error> {
        if self.channel != Channel::Party {
            return Err(Error::Channel);
        }
        if !self.ready() {
            return Err(Error::Busy);
        }
        self.writing = message.framed()?.into();
        Ok(())
    }

    /// Read a single length-delimited frame. Never allocate the advertised
    /// length up front, and leave the following frame in the QUIC stream.
    fn frame(&mut self, limit: usize) -> Result<Option<Vec<u8>>, Error> {
        let Some(id) = self.stream else { return Ok(None) };
        let mut stream = self.connection.recv_stream(id);
        let mut chunks = stream.read(true).map_err(|_| Error::Closed)?;
        let result = loop {
            let end = if let Some(prefix) = self.reading.first_chunk::<4>() {
                let length = u32::from_le_bytes(*prefix) as usize;
                if length > limit {
                    break Err(Error::Message(message::MessageError::TooLong {
                        length,
                        longest: limit,
                    }));
                }
                if self.reading.len() == length + 4 {
                    break Ok(Some(std::mem::take(&mut self.reading)));
                }
                length + 4
            } else {
                4
            };
            match chunks.next(end - self.reading.len()) {
                Ok(Some(chunk)) => self.reading.extend_from_slice(&chunk.bytes),
                Err(noq_proto::ReadError::Blocked) => break Ok(None),
                _ => break Err(Error::Closed),
            }
        };
        let _ = chunks.finalize();
        result
    }

    /// Next complete reply from the account server.
    pub fn reply(&mut self) -> Result<Option<ServerMessage>, Error> {
        if self.channel != Channel::Service {
            return Err(Error::Channel);
        }
        Ok(self
            .frame(ServerMessage::LONGEST)?
            .map(|f| message::read(&f[4..]))
            .transpose()?)
    }

    /// Next complete party message.
    pub fn hear(&mut self) -> Result<Option<PeerMessage>, Error> {
        if self.channel != Channel::Party {
            return Err(Error::Channel);
        }
        Ok(self
            .frame(PeerMessage::LONGEST)?
            .map(|f| PeerMessage::from_frame(&f))
            .transpose()?)
    }

    /// Submit an input update. Newer inputs can replace queued datagrams.
    pub fn play(&mut self, update: &PeerUpdate) -> Result<(), Error> {
        if self.channel != Channel::Party {
            return Err(Error::Channel);
        }
        if self.stream.is_none() {
            return Err(Error::Busy);
        }
        self.connection
            .datagrams()
            .send(message::written(update)?.into(), true)?;
        Ok(())
    }

    /// The next authenticated input update, if any.
    pub fn update(&mut self) -> Result<Option<PeerUpdate>, Error> {
        if self.channel != Channel::Party {
            return Err(Error::Channel);
        }
        if self.stream.is_none() {
            return Ok(None);
        }
        Ok(self
            .connection
            .datagrams()
            .recv()
            .map(|p| message::read(&p))
            .transpose()?)
    }

    /// Prepare a graceful close. Flush the final UDP packets before dropping.
    pub fn close(&mut self, now: Instant) {
        self.stream = None;
        self.connection.close(now, 0u32.into(), Bytes::new());
    }
}
