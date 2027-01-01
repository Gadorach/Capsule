use std::collections::BTreeMap;

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use thiserror::Error;

use super::{MemberNote, Prize, RoomPlace};
use crate::message::{SharedData, SharedDataError};

/// What a computer brings before a game starts. The frontend supplies the
/// voice table and the parts of its save chosen by the game.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoomOffer<V, S> {
    /// Random seed, used when this player hosts.
    pub seed: u64,
    /// Disc edition, used when this player hosts.
    pub edition: String,
    /// Local recording durations.
    pub voices: V,
    /// Only the parts the room needs.
    pub saved: S,
    /// Gifts for everybody, chosen by the host.
    pub gifts: Vec<Prize>,
    /// Prizes belonging to this player.
    pub prizes: Vec<Prize>,
    /// What the player shows the others.
    pub note: MemberNote,
}

/// What a computer brings cannot be given or cannot be used.
#[derive(Debug, Error)]
pub enum OfferError {
    /// It cannot be packed or unpacked.
    #[error("cannot share the save")]
    Data(#[from] SharedDataError),
    /// It cannot be written or read.
    #[error("cannot understand the save")]
    Text(#[from] serde_json::Error),
}

/// The settings used by every player. Saves, notes and prizes remain per player.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoomAgreement<V> {
    /// The host's seed.
    pub seed: u64,
    /// The host's disc edition.
    pub edition: String,
    /// Agreed duration of every clip.
    pub voices: V,
    /// The host's gifts.
    pub gifts: Vec<Prize>,
}

/// The offers do not describe one playable room.
#[derive(Debug, Error)]
pub enum AgreementError<E> {
    /// The game has no host.
    #[error("the game has no host")]
    MissingHost,
    /// A room place should correspond to exactly one player.
    #[error("two players occupy {0:?}")]
    Duplicate(RoomPlace),
    /// The voice tables cannot be combined.
    #[error("the voices of everybody")]
    Voices(#[source] E),
}

impl<V, S> RoomOffer<V, S> {
    /// Packs the offer as the game's JSON inside a bounded shared message.
    ///
    /// # Errors
    /// Fails if serialization fails or the offer is too large.
    pub fn pack(&self) -> Result<SharedData, OfferError>
    where
        V: Serialize,
        S: Serialize,
    {
        Ok(SharedData::pack(&serde_json::to_vec(self)?)?)
    }

    /// Reads an offer, including the one sent by the local player.
    ///
    /// # Errors
    /// Fails if the message is invalid or its contents cannot be read.
    pub fn unpack(data: &SharedData) -> Result<Self, OfferError>
    where
        V: DeserializeOwned,
        S: DeserializeOwned,
    {
        Ok(serde_json::from_slice(&data.unpack()?)?)
    }

    /// Selects the host by place and merges recording durations in seat order.
    /// The caller checks that every expected player has arrived first.
    ///
    /// # Errors
    /// Fails on a missing host, duplicate place or incompatible recordings.
    pub fn agree<'a, E>(
        offers: impl IntoIterator<Item = (RoomPlace, &'a Self)>,
        mut longest: impl FnMut(V, &V) -> Result<V, E>,
    ) -> Result<RoomAgreement<V>, AgreementError<E>>
    where
        V: Clone + 'a,
        S: 'a,
    {
        let mut seats = BTreeMap::new();
        for (place, offer) in offers {
            if seats.insert(place, offer).is_some() {
                return Err(AgreementError::Duplicate(place));
            }
        }
        let host = seats
            .remove(&RoomPlace::HOST)
            .ok_or(AgreementError::MissingHost)?;
        let mut voices = host.voices.clone();
        for other in seats.values() {
            voices = longest(voices, &other.voices).map_err(AgreementError::Voices)?;
        }
        Ok(RoomAgreement {
            seed: host.seed,
            edition: host.edition.clone(),
            voices,
            gifts: host.gifts.clone(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type Offer = RoomOffer<Vec<u16>, BTreeMap<String, serde_json::Value>>;

    fn longer(mut a: Vec<u16>, b: &Vec<u16>) -> Result<Vec<u16>, &'static str> {
        if a.len() != b.len() {
            return Err("other clips");
        }
        for (left, &right) in a.iter_mut().zip(b) {
            *left = (*left).max(right);
        }
        Ok(a)
    }

    #[test]
    fn the_host_is_chosen_by_place_and_each_clip_uses_its_longest_recording() {
        let first = RoomPlace::HOST;
        let second = RoomPlace::try_from(1).unwrap();
        let gift = Prize {
            name: "comet".into(),
            digest: serde_json::from_value(serde_json::json!(vec![3u8; 32])).unwrap(),
        };
        let host = Offer {
            seed: u64::MAX,
            edition: "GG4P08".into(),
            voices: vec![7, 1],
            saved: BTreeMap::new(),
            gifts: vec![gift.clone()],
            prizes: vec![],
            note: "[3]".parse().unwrap(),
        };
        let guest = Offer {
            seed: 5,
            edition: "GG4J08".into(),
            voices: vec![3, 12],
            gifts: vec![],
            prizes: vec![gift],
            ..host.clone()
        };
        let local = Offer::unpack(&host.pack().unwrap()).unwrap();
        let other = Offer::unpack(&guest.pack().unwrap()).unwrap();
        let room = Offer::agree([(second, &other), (first, &local)], longer).unwrap();
        assert_eq!(room.seed, host.seed);
        assert_eq!(room.edition, host.edition);
        assert_eq!(room.gifts, host.gifts);
        assert_eq!(room.voices, [7, 12]);
        assert_eq!(
            room,
            Offer::agree([(first, &local), (second, &other)], longer).unwrap()
        );
        let reversed = Offer::agree([(first, &other), (second, &local)], longer).unwrap();
        assert_eq!(reversed.voices, room.voices);
        assert_eq!(reversed.seed, guest.seed);
        assert!(reversed.gifts.is_empty());
        assert!(matches!(
            Offer::agree([(second, &local)], longer),
            Err(AgreementError::MissingHost)
        ));
        assert!(matches!(
            Offer::agree([(first, &local), (first, &other)], longer),
            Err(AgreementError::Duplicate(_))
        ));
        let wrong = Offer {
            voices: vec![],
            ..other
        };
        assert!(matches!(
            Offer::agree([(first, &local), (second, &wrong)], longer),
            Err(AgreementError::Voices(_))
        ));
    }
}
