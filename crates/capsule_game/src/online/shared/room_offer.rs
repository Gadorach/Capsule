use capsule_screen::saved::{SavedData, SavedSlots};

use super::VoiceLengths;

/// Desktop room offers use the screen runtime's shared save representation.
pub type RoomOffer = capsule_network::room::RoomOffer<VoiceLengths, SavedData>;

/// Some parts of the save the player plays with, as they are now.
pub fn shared_parts(saves: &SavedSlots, parts: &[String]) -> SavedData {
    let (own, saved) = (saves.player.chosen(), SavedData::default());
    for name in parts {
        if let Some(part) = own.get(name) {
            saved.set(name.clone(), part.flatten_clone());
        }
    }
    saved
}

#[cfg(test)]
mod tests {
    use capsule_network::message::SharedData;
    use capsule_network::room::{MemberNote, OfferError, Prize, PrizeDigest};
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
            saved: shared_parts(&own.clone().into(), &parts),
            gifts: vec![prize("comet")],
            prizes: vec![prize("eagle")],
            note: "[3]".parse().expect("a note"),
        };
        let packed = offer.pack().expect("a small save");
        type Portable = capsule_network::room::RoomOffer<
            VoiceLengths,
            std::collections::BTreeMap<String, serde_json::Value>,
        >;
        let portable = Portable::unpack(&packed).expect("read the desktop offer without the screen runtime");
        assert_eq!(portable.saved["campaign"]["name"], "Ed");
        assert!(!portable.saved.contains_key("options"));
        let read = RoomOffer::unpack(&portable.pack().expect("portable offer")).expect("a save");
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
