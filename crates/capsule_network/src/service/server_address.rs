use std::net::SocketAddr;

use crate::account::{PublicKey, PublicKeyError};

/// Where the server is, which the computers find by its key wherever it runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerAddress {
    /// What proves that it is the right one.
    pub key: PublicKey,
    /// Where it can be reached at once, the relays telling it otherwise.
    pub places: Vec<SocketAddr>,
}

/// There is no such server.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ServerAddressError {
    /// The key is not one.
    #[error("the key of the server is not one")]
    Key(#[from] PublicKeyError),
    /// A place is not one.
    #[error("`{place}` is not the address of a server")]
    Place {
        /// What is given.
        place: String,
        /// Why.
        #[source]
        source: std::net::AddrParseError,
    },
}

impl ServerAddress {
    /// The server that has a key, and the places it is known to be at.
    ///
    /// # Errors
    /// Fails when the key or one of the places is wrong.
    pub fn new(key: &str, places: &[impl AsRef<str>]) -> Result<Self, ServerAddressError> {
        let places = places.iter().map(|place| {
            let place = place.as_ref();
            place.parse().map_err(|source| ServerAddressError::Place {
                place: place.to_owned(),
                source,
            })
        });
        Ok(Self {
            key: key.parse()?,
            places: places.collect::<Result<_, _>>()?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_server_is_known_by_its_key() {
        let key = PublicKey::new([7; PublicKey::BYTES]);
        let known = ServerAddress::new(&key.to_string(), &["127.0.0.1:4000"]).expect("a server");
        assert_eq!(known.key, key);
        assert_eq!(known.places, ["127.0.0.1:4000".parse().expect("an address")]);
        let places: [&str; 0] = [];
        assert!(matches!(
            ServerAddress::new("7", &places),
            Err(ServerAddressError::Key(_))
        ));
        assert!(matches!(
            ServerAddress::new(&key.to_string(), &["somewhere"]),
            Err(ServerAddressError::Place { .. })
        ));
    }
}
