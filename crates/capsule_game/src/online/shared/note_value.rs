use capsule_network::party::MemberNote;
use rhai::Dynamic;
use tracing::debug;

/// What the scripts read of what a player shows, or nothing when it means nothing.
///
/// It is as short as a note, and what reads it refuses values that hold too many others inside each other.
pub fn note_value(note: &MemberNote) -> Dynamic {
    if note.is_empty() {
        return Dynamic::UNIT;
    }
    serde_json::from_str(note.as_str()).unwrap_or_else(|error| {
        debug!(%error, "what a player shows means nothing");
        Dynamic::UNIT
    })
}

#[cfg(test)]
mod tests {
    use rhai::Engine;

    use super::*;

    fn read(text: &str) -> Dynamic {
        note_value(&text.parse().expect("a short text"))
    }

    #[test]
    fn a_value_comes_back_as_it_was() {
        let value = Engine::new().eval::<Dynamic>(
            r#"#{ banner: "blue", borgs: [#{ id: "pl0000", level: 3 }], x: 0.1, team: (), is_set: true }"#,
        );
        let value = value.expect("a value");
        let text = serde_json::to_string(&value).expect("a text");
        assert_eq!(format!("{:?}", read(&text)), format!("{value:?}"));
    }

    #[test]
    fn what_means_nothing_is_nothing() {
        let deep = ["[", "]"].map(|sign| sign.repeat(1000)).concat();
        for text in ["", " ", "{", "null", "nothing", "[1, 2", "1 2", &deep] {
            assert!(read(text).is_unit(), "{text:.20}");
        }
    }
}
