use iroh::RelayUrl;
use url::{Host, Url};

/// The computers that help those of the players to find each other, none of which knows who plays nor what.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MeetingPlace {
    /// Those that a computer goes through until it reaches another one by itself, and for good when it never does.
    relays: Vec<RelayUrl>,
    /// The one that remembers who has which name, and through which relay each player is found.
    directory: Url,
}

/// There is no meeting place.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MeetingPlaceError {
    /// Something is not an address.
    #[error("`{address}` is not an address")]
    Address {
        /// What is given.
        address: String,
        /// Why.
        #[source]
        source: url::ParseError,
    },
    /// No relay is given.
    #[error("a meeting place needs a relay")]
    NoRelay,
}

impl MeetingPlace {
    /// The place that some addresses name.
    ///
    /// # Errors
    /// Fails when one of them is wrong, or when no relay is given.
    pub fn new(relays: &[impl AsRef<str>], directory: &str) -> Result<Self, MeetingPlaceError> {
        let relays = relays
            .iter()
            .map(|relay| address(relay.as_ref()).map(RelayUrl::from));
        let relays = relays.collect::<Result<Vec<_>, _>>()?;
        if relays.is_empty() {
            return Err(MeetingPlaceError::NoRelay);
        }
        Ok(Self {
            relays,
            directory: address(directory)?,
        })
    }

    /// The relays.
    pub(crate) fn relays(&self) -> &[RelayUrl] {
        &self.relays
    }

    /// The directory.
    pub(crate) const fn directory(&self) -> &Url {
        &self.directory
    }

    /// Whether everything is on this very computer, which then has nobody to hear from outside.
    pub(crate) fn is_local(&self) -> bool {
        let is_local = |url: &Url| match url.host() {
            Some(Host::Ipv4(address)) => address.is_loopback(),
            Some(Host::Ipv6(address)) => address.is_loopback(),
            Some(Host::Domain(_)) | None => false,
        };
        is_local(&self.directory) && self.relays.iter().all(|relay| is_local(relay))
    }
}

fn address(text: &str) -> Result<Url, MeetingPlaceError> {
    Url::parse(text).map_err(|source| MeetingPlaceError::Address {
        address: text.to_owned(),
        source,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_needs_addresses() {
        let place = MeetingPlace::new(&["https://relay.test"], "https://names.test/pkarr");
        assert!(!place.expect("a place").is_local());
        let place = MeetingPlace::new(&["http://127.0.0.1:80"], "http://[::1]:81/pkarr");
        assert!(place.expect("a place").is_local());
        let relays: [&str; 0] = [];
        assert_eq!(
            MeetingPlace::new(&relays, "https://names.test"),
            Err(MeetingPlaceError::NoRelay)
        );
        assert!(matches!(
            MeetingPlace::new(&["relay"], "https://names.test"),
            Err(MeetingPlaceError::Address { .. })
        ));
    }
}
