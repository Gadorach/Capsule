use capsule_network::message::{SharedData, SharedDataError};
use capsule_network::party::MemberNote;
use capsule_network::service::Prize;
use capsule_screen::saved::{SavedData, SavedSlots};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::VoiceLengths;

/// What a computer brings to the game that everybody shares.
///
/// The game starts from what comes back from here on every computer, the one that brings it too.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoomOffer {
    /// What the luck of the game comes from, when the computer has made the room.
    pub seed: u64,
    /// Edition of the game that the player has, whose rules are those of everybody when the computer has made the room.
    pub edition: String,
    /// How long the voices of the player last.
    pub voices: VoiceLengths,
    /// What the others need of what the player keeps.
    pub saved: SavedData,
    /// What the server gives to everybody, which counts when the computer has made the room.
    pub gifts: Vec<Prize>,
    /// What the player has won, whose files come from the server.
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

impl RoomOffer {
    /// Some parts of the save the player plays with, as they are now.
    pub fn parts(saves: &SavedSlots, parts: &[String]) -> SavedData {
        let (own, saved) = (saves.player.chosen(), SavedData::default());
        for name in parts {
            if let Some(part) = own.get(name) {
                saved.set(name.clone(), part.flatten_clone());
            }
        }
        saved
    }

    /// Packs it for the other computers.
    ///
    /// # Errors
    /// Fails when it takes too much room.
    pub fn pack(&self) -> Result<SharedData, OfferError> {
        Ok(SharedData::pack(&serde_json::to_vec(self)?)?)
    }

    /// Unpacks what a computer has brought.
    ///
    /// # Errors
    /// Fails when it is not what a computer brings.
    pub fn unpack(data: &SharedData) -> Result<Self, OfferError> {
        Ok(serde_json::from_slice(&data.unpack()?)?)
    }
}

#[cfg(test)]
mod tests {
    use capsule_network::service::PrizeDigest;
    use rhai::{Engine, INT};

    use super::*;

    fn prize(name: &str) -> Prize {
        Prize {
            name: name.to_owned(),
            digest: PrizeDigest::of(name.as_bytes()),
        }
    }

    #[test]
    fn only_what_the_others_need_is_given() {
        let own = SavedData::default();
        let campaign = Engine::new().eval(r#"#{ name: "Ed", forces: [1, 0.1], best: () }"#);
        own.set("campaign".to_owned(), campaign.expect("a campaign"));
        own.set("options".to_owned(), INT::from(3).into());
        let parts = ["campaign", "nothing"].map(str::to_owned);
        let offer = RoomOffer {
            seed: 7,
            edition: "GG4J08".to_owned(),
            voices: VoiceLengths::default(),
            saved: RoomOffer::parts(&own.clone().into(), &parts),
            gifts: vec![prize("comet")],
            prizes: vec![prize("eagle")],
            note: "[3]".parse().expect("a note"),
        };
        let read = RoomOffer::unpack(&offer.pack().expect("a small save")).expect("a save");
        assert_eq!(read.seed, 7);
        assert_eq!(read.edition, offer.edition);
        assert_eq!((&read.gifts, &read.prizes), (&offer.gifts, &offer.prizes));
        assert_eq!(read.note, offer.note);
        let texts = [&read.saved, &own].map(|saved| format!("{:?}", saved.get("campaign")));
        assert_eq!(texts[0], texts[1]);
        assert!(read.saved.get("options").is_none() && read.saved.get("nothing").is_none());
    }

    #[test]
    fn anything_else_is_refused() {
        let deep = "[".repeat(100_000);
        let long = "a".repeat(MemberNote::LONGEST + 1);
        for text in [
            "",
            "3",
            "{}",
            r#"{ "seed": 1 }"#,
            r#"{ "seed": 1, "voices": {}, "saved": {}, "gifts": [], "prizes": [], "note": "" }"#,
            r#"{ "seed": -1, "edition": "", "voices": {}, "saved": {}, "gifts": [], "prizes": [], "note": "" }"#,
            r#"{ "seed": 1, "edition": "", "voices": {}, "saved": {}, "prizes": [], "note": "" }"#,
            r#"{ "seed": 1, "edition": "", "voices": {}, "saved": {}, "gifts": [], "note": "" }"#,
            r#"{ "seed": 1, "edition": "", "voices": {}, "saved": {}, "gifts": [], "prizes": [] }"#,
            r#"{ "seed": 1, "edition": "", "voices": {}, "saved": {}, "gifts": [], "prizes": [], "note": "", "script": "" }"#,
            &format!(
                r#"{{ "seed": 1, "edition": "", "voices": {{}}, "saved": {{}}, "gifts": [], "prizes": [], "note": "{long}" }}"#
            ),
            &format!(r#"{{ "seed": 1, "edition": "", "voices": {{}}, "saved": {{ "campaign": {deep}"#),
        ] {
            let data = SharedData::pack(text.as_bytes()).expect("a few bytes");
            assert!(RoomOffer::unpack(&data).is_err(), "{text:.60}");
        }
        let noise = SharedData::try_from(vec![1, 2, 3]).expect("a few bytes");
        assert!(matches!(RoomOffer::unpack(&noise), Err(OfferError::Data(_))));
    }
}
