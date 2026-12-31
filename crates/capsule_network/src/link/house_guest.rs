use iroh::endpoint::{Connection, RecvStream, SendStream};

use crate::account::PlayerName;

/// A player who has an account and comes to the server to play with others.
#[derive(Debug)]
pub struct HouseGuest {
    /// The name of the account, whose key the connection has proved.
    pub name: PlayerName,
    /// The connection.
    pub connection: Connection,
    /// Where the player listens.
    pub sending: SendStream,
    /// Where the player talks.
    pub receiving: RecvStream,
}
