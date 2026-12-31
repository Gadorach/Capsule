use toml::{Table, Value};

use super::merge::{ADD_FIELD, FILE_DETAILS, FILE_FIELD, removal};

/// The changes that make `wanted` of `base` once they are merged into it.
///
/// A list that only has more items at its end is completed, and any other one is replaced.
#[must_use]
pub fn difference(base: &Table, wanted: &Table) -> Table {
    // Another file is taken without anything that was said of the first one.
    let is_other_file = wanted.contains_key(FILE_FIELD) && base.get(FILE_FIELD) != wanted.get(FILE_FIELD);
    let known = |field: &str| {
        let is_forgotten = is_other_file && FILE_DETAILS.contains(&field);
        base.get(field).filter(|_| !is_forgotten)
    };
    let mut changes = Table::new();
    for (field, value) in wanted {
        let change = match (known(field), value) {
            (Some(before), value) if before == value => None,
            (Some(Value::Table(before)), Value::Table(value)) => {
                Some(Value::Table(difference(before, value)))
            }
            (Some(Value::Array(before)), Value::Array(items)) => Some(items_after(before, items)),
            _ => Some(value.clone()),
        };
        if let Some(change) = change {
            changes.insert(field.clone(), change);
        }
    }
    for field in base.keys().filter(|field| !wanted.contains_key(*field)) {
        if known(field).is_some() {
            changes.insert(field.clone(), Value::Table(removal()));
        }
    }
    changes
}

/// What makes a list of another one.
fn items_after(before: &[Value], items: &[Value]) -> Value {
    match items.strip_prefix(before) {
        Some(added) if !before.is_empty() => {
            let added = Value::Array(added.to_vec());
            Value::Table(Table::from_iter([(ADD_FIELD.to_owned(), added)]))
        }
        _ => Value::Array(items.to_vec()),
    }
}

#[cfg(test)]
mod tests {
    use super::super::merge;
    use super::*;

    fn table(text: &str) -> Table {
        toml::from_str(text).expect("a table")
    }

    /// The changes, once it is certain that they do what they are for.
    fn changes(base: &str, wanted: &str) -> Table {
        let (base, wanted) = (table(base), table(wanted));
        let changes = difference(&base, &wanted);
        let mut merged = base;
        merge(&mut merged, changes.clone());
        assert_eq!(merged, wanted);
        changes
    }

    #[test]
    fn only_what_changes_is_told() {
        let base = "speed = 1\nname = 'a'\n[jump]\nspeed = 2\nticks = 3";
        assert_eq!(changes(base, base), Table::new());
        assert_eq!(
            changes(
                base,
                "speed = 1\nname = 'b'\nsize = 4\n[jump]\nspeed = 2\nticks = 5"
            ),
            table("name = 'b'\nsize = 4\n[jump]\nticks = 5")
        );
    }

    #[test]
    fn what_goes_away_is_removed() {
        let base = "speed = 1\n[jump]\nspeed = 2\n[jump.sound]\nname = 'a'";
        assert_eq!(
            changes(base, "[jump]\nspeed = 2"),
            table("speed = { remove = true }\njump = { sound = { remove = true } }")
        );
    }

    #[test]
    fn a_longer_list_is_completed_and_another_one_replaced() {
        let base = "speeds = [1, 2]\nnames = []";
        assert_eq!(
            changes(base, "speeds = [1, 2, 3]\nnames = ['a']"),
            table("speeds = { add = [3] }\nnames = ['a']")
        );
        assert_eq!(
            changes(base, "speeds = [2, 1]\nnames = []"),
            table("speeds = [2, 1]")
        );
        assert_eq!(changes(base, "speeds = [1]\nnames = []"), table("speeds = [1]"));
    }

    #[test]
    fn a_table_can_become_something_else() {
        assert_eq!(changes("speed = { usual = 1 }", "speed = 2"), table("speed = 2"));
        assert_eq!(
            changes("speed = 2", "speed = { usual = 1 }"),
            table("speed = { usual = 1 }")
        );
    }

    #[test]
    fn another_file_says_again_what_it_keeps() {
        let base = "model = { file = 'a.pzz', entry = 3, dye = 'blue' }";
        assert_eq!(
            changes(base, "model = { file = 'b.pzz', entry = 3 }"),
            table("model = { file = 'b.pzz', entry = 3 }")
        );
        assert_eq!(
            changes(base, "model = { file = 'a.pzz', entry = 3 }"),
            table("model = { dye = { remove = true } }")
        );
    }
}
