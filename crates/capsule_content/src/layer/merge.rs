use toml::{Table, Value};

pub(super) const REMOVE_FIELD: &str = "remove";
pub(super) const ADD_FIELD: &str = "add";
/// The file a table refers to.
pub(super) const FILE_FIELD: &str = "file";
/// What is said of this file alone: the position to read in it, and what changes its colours.
pub(super) const FILE_DETAILS: [&str; 2] = ["entry", "dye"];

/// Whether the table asks for the removal of what it completes.
pub(super) fn is_removal(table: &Table) -> bool {
    table.get(REMOVE_FIELD) == Some(&Value::Boolean(true))
}

/// The table that asks for the removal of what it completes.
#[must_use]
pub fn removal() -> Table {
    Table::from_iter([(REMOVE_FIELD.to_owned(), Value::Boolean(true))])
}

/// What a table adds at the end of a list, when it has nothing else.
pub(super) fn additions(table: &Table) -> Option<&Vec<Value>> {
    table
        .get(ADD_FIELD)
        .filter(|_| table.len() == 1)
        .and_then(Value::as_array)
}

/// Completes `target` with `changes`: tables are merged, other values are replaced.
///
/// A table whose only field is `add` completes a list instead of replacing it.
/// Another file is taken as it is, unless the changes also say something of it.
pub fn merge(target: &mut Table, changes: Table) {
    if changes.contains_key(FILE_FIELD) {
        for detail in FILE_DETAILS {
            target.remove(detail);
        }
    }
    for (field, change) in changes {
        match change {
            Value::Table(changes) if is_removal(&changes) => {
                target.remove(&field);
            }
            Value::Table(changes) if additions(&changes).is_some() => {
                let added = additions(&changes).cloned().unwrap_or_default();
                if let Some(Value::Array(current)) = target.get_mut(&field) {
                    current.extend(added);
                } else {
                    target.insert(field, Value::Array(added));
                }
            }
            Value::Table(changes) => {
                if let Some(Value::Table(current)) = target.get_mut(&field) {
                    merge(current, changes);
                } else {
                    let mut added = Table::new();
                    merge(&mut added, changes);
                    target.insert(field, Value::Table(added));
                }
            }
            value => {
                target.insert(field, value);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(text: &str) -> Table {
        toml::from_str(text).expect("valid table")
    }

    #[test]
    fn a_change_only_touches_its_fields() {
        let mut target = table("speed = 1\n[jump]\nspeed = 2\nticks = 3\n[jump.sound]\nname = 'a'");
        merge(&mut target, table("[jump]\nspeed = 5"));
        assert_eq!(
            target,
            table("speed = 1\n[jump]\nspeed = 5\nticks = 3\n[jump.sound]\nname = 'a'")
        );
    }

    #[test]
    fn a_table_can_be_removed() {
        let mut target = table("[transitions.stop]\nto = 'idle'\n[transitions.fall]\nto = 'fall'");
        merge(&mut target, table("[transitions.stop]\nremove = true"));
        assert_eq!(target, table("[transitions.fall]\nto = 'fall'"));
    }

    #[test]
    fn another_file_keeps_nothing_of_the_first_one() {
        let base = table("model = { file = 'a.pzz', entry = 3, dye = 'blue' }");
        let changed = |changes: &str| {
            let mut target = base.clone();
            merge(&mut target, table(changes));
            target
        };
        assert_eq!(
            changed("model.file = 'b.fbx'"),
            table("model = { file = 'b.fbx' }")
        );
        let whole = "model = { file = 'b.pzz', entry = 1, dye = 'red' }";
        assert_eq!(changed(whole), table(whole));
        assert_eq!(
            changed("model.entry = 4"),
            table("model = { file = 'a.pzz', entry = 4, dye = 'blue' }")
        );
    }

    #[test]
    fn a_list_is_replaced() {
        let mut target = table("speeds = [1, 2, 3]");
        merge(&mut target, table("speeds = [4]"));
        assert_eq!(target, table("speeds = [4]"));
    }

    #[test]
    fn a_list_can_be_completed() {
        let mut target = table("speeds = [1, 2]");
        merge(
            &mut target,
            table("speeds = { add = [3] }\nnames = { add = ['a'] }"),
        );
        assert_eq!(target, table("speeds = [1, 2, 3]\nnames = ['a']"));
        merge(&mut target, table("speeds = { add = [4] }"));
        assert_eq!(target, table("speeds = [1, 2, 3, 4]\nnames = ['a']"));
    }
}
