//! Reads what the script of a screen holds.

use rhai::{Dynamic, INT};

/// The part reached through fields and positions, or nothing.
pub fn part(memory: &Dynamic, path: &[&str]) -> Dynamic {
    let Some((name, rest)) = path.split_first() else {
        return memory.flatten_clone();
    };
    if let Ok(map) = memory.as_map_ref() {
        return map.get(*name).map_or(Dynamic::UNIT, |value| part(value, rest));
    }
    if let (Ok(array), Ok(position)) = (memory.as_array_ref(), name.parse::<usize>()) {
        return array
            .get(position)
            .map_or(Dynamic::UNIT, |value| part(value, rest));
    }
    Dynamic::UNIT
}

/// A number, 0 when there is none.
#[must_use]
pub fn number(memory: &Dynamic, path: &[&str]) -> INT {
    part(memory, path).as_int().unwrap_or_default()
}

/// A word, empty when there is none.
#[must_use]
pub fn word(memory: &Dynamic, path: &[&str]) -> String {
    part(memory, path).into_string().unwrap_or_default()
}

/// The parts of a list, none when it is not one.
#[must_use]
pub fn list(memory: &Dynamic, path: &[&str]) -> Vec<Dynamic> {
    part(memory, path).into_array().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use rhai::Engine;

    use super::*;

    #[test]
    fn a_path_goes_through_maps_and_lists() {
        let memory: Dynamic = Engine::new()
            .eval(r##"#{ places: [#{ name: "park" }, #{ name: "house", doors: [1, 2] }] }"##)
            .expect("a valid value");
        assert_eq!(word(&memory, &["places", "1", "name"]), "house");
        assert_eq!(number(&memory, &["places", "1", "doors", "1"]), 2);
        assert_eq!(list(&memory, &["places"]).len(), 2);
        assert!(part(&memory, &["places", "2", "name"]).is_unit());
    }
}
