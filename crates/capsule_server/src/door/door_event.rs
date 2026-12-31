use capsule_network::account::PublicKey;
use capsule_network::service::{PlayerRequest, PrizeRequest, ServerSignIn};
use iroh::endpoint::{Connection, RecvStream, SendStream};

/// Something that comes from the network.
#[derive(Debug)]
pub enum DoorEvent {
    /// A player wants to come in.
    Arrived {
        /// What the player wants, whose key the connection has proved.
        sign_in: ServerSignIn,
        /// The connection.
        connection: Connection,
        /// Where the player listens.
        sending: SendStream,
        /// Where the player talks.
        receiving: RecvStream,
    },
    /// A player comes to play with others.
    Visited {
        /// The connection, which has proved the key of the player.
        connection: Connection,
        /// Where the player listens.
        sending: SendStream,
        /// Where the player talks.
        receiving: RecvStream,
    },
    /// A player asks something.
    Asked {
        /// The player.
        player: PublicKey,
        /// The connection it comes from.
        line: usize,
        /// What the player asks.
        request: PlayerRequest,
    },
    /// A player wants the files of a prize.
    Wanted {
        /// The player.
        player: PublicKey,
        /// What the player wants.
        request: PrizeRequest,
        /// Where the files go.
        sending: SendStream,
    },
    /// Nothing comes from a player any more.
    Left {
        /// The player.
        player: PublicKey,
        /// The connection that is over.
        line: usize,
    },
}
