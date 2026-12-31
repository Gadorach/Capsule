use toml::Table;

/// What is before the number of a name.
const NUMBER_SIGN: char = '_';
/// Number of the first copy of something whose name has no number.
const FIRST_COPY: u64 = 2;

/// What is before the number that ends a name, and this number.
pub fn split_number(name: &str) -> Option<(&str, &str)> {
    let (kind, number) = name.rsplit_once(NUMBER_SIGN)?;
    let is_number = !number.is_empty() && number.bytes().all(|letter| letter.is_ascii_digit());
    is_number.then_some((kind, number))
}

/// The same as [`split_number`], a name that is only a number having nothing before it.
fn numbered(name: &str) -> Option<(&str, &str)> {
    let is_number = !name.is_empty() && name.bytes().all(|letter| letter.is_ascii_digit());
    if is_number {
        Some(("", name))
    } else {
        split_number(name)
    }
}

/// A name that a table does not have, for a copy of what it has under another one.
pub fn free_name(table: &Table, name: &str) -> String {
    let (start, first, digits) = match numbered(name) {
        Some((_, number)) => {
            let start = name.strip_suffix(number).unwrap_or_default();
            (
                start.to_owned(),
                number.parse().unwrap_or(FIRST_COPY),
                number.len(),
            )
        }
        None => (format!("{name}{NUMBER_SIGN}"), FIRST_COPY, 0),
    };
    let names = (first..).map(|number| format!("{start}{number:0digits$}"));
    let mut free = names.filter(|name| !table.contains_key(name));
    free.next().unwrap_or_else(|| name.to_owned())
}

/// The fields of a table, those that only differ by a number following each other.
pub fn in_order(table: &Table) -> Vec<&str> {
    let kind = |name: &'_ str| numbered(name).map(|(kind, _)| kind.to_owned());
    let mut names: Vec<_> = table.keys().map(String::as_str).collect();
    let kinds: Vec<_> = names.iter().map(|name| kind(name)).collect();
    names.sort_by_cached_key(|name| {
        let own = kind(name);
        let first = own.is_some().then(|| kinds.iter().position(|kind| *kind == own));
        let position = || table.keys().position(|key| key == name);
        let number = numbered(name).and_then(|(_, number)| number.parse::<u64>().ok());
        (first.unwrap_or_else(position), number)
    });
    names
}

#[cfg(test)]
mod tests {
    use capsule_content::layer::typed_text;

    use super::*;

    #[test]
    fn the_number_that_ends_a_name_is_told_apart() {
        assert_eq!(split_number("music_07"), Some(("music", "07")));
        assert_eq!(split_number("quick_shot"), None);
        assert_eq!(split_number("stage_"), None);
        assert_eq!(split_number("st0a"), None);
    }

    #[test]
    fn numbered_fields_follow_their_numbers() {
        let table: Table = typed_text("size = 1\nstrike_10 = 1\nspeed = 1\nstrike_2 = 1").expect("a table");
        assert_eq!(in_order(&table), ["size", "strike_2", "strike_10", "speed"]);
    }

    #[test]
    fn numbers_alone_follow_each_other() {
        let table: Table = typed_text("0 = 1\n10 = 1\n9 = 1").expect("a table");
        assert_eq!(in_order(&table), ["0", "9", "10"]);
    }

    #[test]
    fn a_copy_gets_the_next_free_number() {
        let table: Table =
            typed_text("strike_2 = 1\nstrike_3 = 1\nshot = 1\n8 = 1\n9 = 1\nmusic_07 = 1").expect("a table");
        assert_eq!(free_name(&table, "strike_2"), "strike_4");
        assert_eq!(free_name(&table, "shot"), "shot_2");
        assert_eq!(free_name(&table, "8"), "10");
        assert_eq!(free_name(&table, "music_07"), "music_08");
    }
}
