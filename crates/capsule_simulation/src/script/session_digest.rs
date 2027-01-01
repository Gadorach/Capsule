use std::hash::{DefaultHasher, Hasher as _};

use capsule_content::definition::common::DefinitionId;
use rhai::{Array, Dynamic, Map};

/// What the scripts keep that is only seen or heard, which not every edition of the game has in the same way.
const SHOWN_NAMES: [&str; 2] = ["mouth", "music"];

/// Sums up in a number what a game is made of, for two computers that play the same game to have the same number.
#[derive(Debug, Default)]
pub struct SessionDigest(DefaultHasher);

impl SessionDigest {
    /// Compares a running session at a lockstep tick. Openings are ordered
    /// from the suspended screens to the active one. A loading screen can
    /// have an opening before it has a script or a battle.
    #[must_use]
    pub fn running<'a>(
        seed: u64,
        ticks: u32,
        openings: impl IntoIterator<Item = (&'a str, &'a Map)>,
        screen: Option<(u64, Dynamic)>,
        battle: Option<u64>,
    ) -> u64 {
        let mut digest = Self::default();
        digest.number(seed);
        digest.number(ticks.into());
        for (name, arguments) in openings {
            digest.name(name);
            digest.map(arguments);
        }
        if let Some((luck, voices)) = screen {
            digest.number(luck);
            digest.part(&voices);
        }
        if let Some(battle) = battle {
            digest.number(battle);
        }
        digest.finish()
    }

    /// Checks that a late arrival receives the same screen arguments and
    /// saved values, in player, guest and remaining slot order.
    #[must_use]
    pub fn opening(arguments: &Dynamic, player: i64, slots: impl IntoIterator<Item = Map>) -> u64 {
        let mut digest = Self::default();
        digest.part(arguments);
        digest.number(player.cast_unsigned());
        for slot in slots {
            digest.map(&slot);
        }
        digest.finish()
    }

    /// Adds a number.
    fn number(&mut self, number: u64) {
        self.0.write_u64(number);
    }

    /// Adds a name.
    fn name(&mut self, name: &str) {
        self.0.write(name.as_bytes());
        self.number(name.len() as u64);
    }

    /// Adds what the scripts keep.
    ///
    /// Only the type of what is neither data nor an identifier counts, since a computer can have a mod that only changes the texts.
    fn part(&mut self, part: &Dynamic) {
        self.name(part.type_name());
        if let Some(map) = part.read_lock::<Map>() {
            self.map(&map);
        } else if let Some(list) = part.read_lock::<Array>() {
            self.number(list.len() as u64);
            list.iter().for_each(|element| self.part(element));
        } else if let Ok(number) = part.as_int() {
            self.number(number.cast_unsigned());
        } else if let Ok(number) = part.as_float() {
            self.number(number.to_bits().into());
        } else if let Ok(is_true) = part.as_bool() {
            self.number(is_true.into());
        } else if let Ok(text) = part.as_immutable_string_ref()
            && text.parse::<DefinitionId>().is_ok()
        {
            self.name(&text);
        }
    }

    /// Adds what the scripts keep under some names, but for what is only seen or heard.
    fn map(&mut self, map: &Map) {
        self.number(map.len() as u64);
        for (name, part) in map {
            self.name(name);
            if !SHOWN_NAMES.contains(&name.as_str()) {
                self.part(part);
            }
        }
    }

    /// The number.
    fn finish(&self) -> u64 {
        self.0.finish()
    }
}

#[cfg(test)]
mod tests {
    use rhai::Engine;

    use super::*;

    fn digest(script: &str) -> u64 {
        let mut digest = SessionDigest::default();
        digest.part(&Engine::new().eval(script).expect("some data"));
        digest.finish()
    }

    #[test]
    fn running_uses_the_desktop_session_field_order() {
        let args = Map::from([("port".into(), Dynamic::from_int(1))]);
        let voices = Dynamic::from_array(vec![Dynamic::from_int(7)]);
        let mut desktop = SessionDigest::default();
        desktop.number(900);
        desktop.number(120);
        desktop.name("online_games");
        desktop.map(&Map::new());
        desktop.name("online_battle");
        desktop.map(&args);
        desktop.number(42);
        desktop.part(&voices);
        desktop.number(746);
        let menu = Map::new();
        let stack = [("online_games", &menu), ("online_battle", &args)];
        let run = |ticks, luck, battle| {
            SessionDigest::running(900, ticks, stack, Some((luck, voices.clone())), battle)
        };
        assert_eq!(desktop.finish(), run(120, 42, Some(746)));
        assert_ne!(desktop.finish(), run(121, 42, Some(746)));
        assert_ne!(desktop.finish(), run(120, 43, Some(746)));
        assert_ne!(desktop.finish(), run(120, 42, None));
        assert_ne!(
            desktop.finish(),
            SessionDigest::running(900, 120, stack, None, Some(746))
        );
    }

    #[test]
    fn the_smallest_difference_gives_another_number() {
        let first = r#"#{ borg: "pl0000", level: 3, share: 0.5, is_new: true, list: [1, 2] }"#;
        assert_eq!(digest(first), digest(first));
        for other in [
            r#"#{ borg: "pl0001", level: 3, share: 0.5, is_new: true, list: [1, 2] }"#,
            r#"#{ borg: "pl0000", level: 4, share: 0.5, is_new: true, list: [1, 2] }"#,
            r#"#{ borg: "pl0000", level: 3, share: 0.25, is_new: true, list: [1, 2] }"#,
            r#"#{ borg: "pl0000", level: 3, share: 0.5, is_new: false, list: [1, 2] }"#,
            r#"#{ borg: "pl0000", level: 3, share: 0.5, is_new: true, list: [2, 1] }"#,
            r#"#{ borg: "pl0000", level: 3, share: 0.5, is_new: true, list: [1] }"#,
        ] {
            assert_ne!(digest(first), digest(other), "{other}");
        }
    }

    #[test]
    fn what_only_some_discs_have_does_not_count() {
        let first = digest("#{ music: 15, voices: [#{ speaker: 3, mouth: 2 }] }");
        assert_eq!(
            first,
            digest("#{ music: 31, voices: [#{ speaker: 3, mouth: () }] }")
        );
        assert_ne!(
            first,
            digest("#{ music: 15, voices: [#{ speaker: 4, mouth: 2 }] }")
        );
    }

    #[test]
    fn the_names_shown_to_the_player_do_not_count() {
        assert_eq!(
            digest(r#"#{ name: "Robot Ninja" }"#),
            digest(r#"#{ name: "Ninja Robot" }"#)
        );
        assert_ne!(digest(r#"#{ name: "Robot Ninja" }"#), digest("#{ name: () }"));
    }
}
