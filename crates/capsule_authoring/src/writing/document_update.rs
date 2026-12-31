use std::mem;

use toml::{Table, Value};
use toml_edit::{Array, ArrayOfTables, Item, TableLike};

use super::value_layout::{WIDEST_LINE, item};

/// Changes what differs between two states of a table in the text that has the first one.
pub(super) fn update(text: &mut dyn TableLike, before: &Table, after: &Table) {
    for name in before.keys().filter(|name| !after.contains_key(*name)) {
        text.remove(name);
    }
    for (name, value) in after {
        let before = before.get(name).filter(|_| text.contains_key(name));
        if before == Some(value) {
            continue;
        }
        match text.get_mut(name) {
            Some(place) => replace(place, before, value),
            None => {
                text.insert(name, item(value));
            }
        }
    }
}

/// Changes what differs between two values where the first one is written.
fn replace(place: &mut Item, before: Option<&Value>, after: &Value) {
    match (before, after) {
        (Some(Value::Table(before)), Value::Table(after)) => {
            if let Some(table) = place.as_table_like_mut() {
                return update(table, before, after);
            }
        }
        (Some(Value::Array(before)), Value::Array(after)) => {
            if let Some(tables) = place.as_array_of_tables_mut()
                && replace_tables(tables, before, after)
            {
                return;
            }
            if let Some(list) = place.as_array_mut()
                && replace_items(list, before, after)
            {
                return;
            }
        }
        _ => {}
    }
    let mut new = item(after);
    if let (Some(new), Some(old)) = (new.as_value_mut(), place.as_value()) {
        // What somebody has written after the value stays there.
        *new.decor_mut() = old.decor().clone();
    }
    *place = new;
}

/// What two lists share at both ends, as the lengths of their beginnings and of their ends.
fn shared_ends(before: &[Value], after: &[Value]) -> (usize, usize) {
    let shortest = before.len().min(after.len());
    let start = before
        .iter()
        .zip(after)
        .take_while(|(before, after)| before == after)
        .count();
    let ends = before.iter().rev().zip(after.iter().rev());
    let end = ends.take_while(|(before, after)| before == after).count();
    (start, end.min(shortest - start))
}

/// Changes the tables of a list that have a title each, and tells whether they can keep it.
fn replace_tables(tables: &mut ArrayOfTables, before: &[Value], after: &[Value]) -> bool {
    let Item::ArrayOfTables(new) = item(&Value::Array(after.to_vec())) else {
        return false;
    };
    if tables.len() != before.len() {
        return false;
    }
    let (start, end) = shared_ends(before, after);
    if before.len() == after.len() {
        for (position, table) in tables.iter_mut().enumerate() {
            if let (Value::Table(before), Value::Table(after)) = (&before[position], &after[position]) {
                update(table, before, after);
            }
        }
        return true;
    }
    let old = mem::take(tables).into_iter().collect::<Vec<_>>();
    let kept = old[..start].iter().cloned();
    let added = new.into_iter().skip(start).take(after.len() - start - end);
    let rest = old[old.len() - end..].iter().cloned();
    for mut table in kept.chain(added).chain(rest) {
        // Without a place of its own, a table comes after the one before it.
        table.set_position(None);
        tables.push(table);
    }
    true
}

/// Changes the items of a list, and tells whether they can stay where they are.
fn replace_items(list: &mut Array, before: &[Value], after: &[Value]) -> bool {
    if list.len() != before.len() || before.is_empty() || after.is_empty() {
        return false;
    }
    let is_on_lines = |list: &Array| {
        list.iter().any(|item| {
            let before = item.decor().prefix().and_then(|before| before.as_str());
            before.is_some_and(|before| before.contains('\n'))
        })
    };
    let has_lines = is_on_lines(list);
    let Item::Value(new) = item(&Value::Array(after.to_vec())) else {
        return false;
    };
    let Some(new) = new.as_array() else {
        return false;
    };
    let (start, end) = shared_ends(before, after);
    if before.len() == after.len() {
        for position in start..after.len() - end {
            let Some(place) = list.get_mut(position) else {
                return false;
            };
            let mut changed = Item::Value(place.clone());
            replace(&mut changed, Some(&before[position]), &after[position]);
            if let Item::Value(changed) = changed {
                *place = changed;
            }
        }
    } else {
        let decor = list.get(0).map(|first| first.decor().clone());
        for _ in start..before.len() - end {
            list.remove(start);
        }
        for position in start..after.len() - end {
            let Some(mut added) = new.get(position).cloned() else {
                return false;
            };
            if let Some(decor) = &decor {
                let line = decor.prefix().and_then(|before| before.as_str());
                let line = line.and_then(|before| before.rfind('\n').map(|start| &before[start..]));
                added.decor_mut().set_prefix(line.unwrap_or_default());
                added.decor_mut().set_suffix("");
            }
            list.insert_formatted(position, added);
        }
    }
    if !has_lines {
        list.fmt();
    }
    has_lines || list.to_string().len() <= WIDEST_LINE
}

#[cfg(test)]
mod tests {
    use toml_edit::DocumentMut;

    use super::*;

    /// The text once it has other values, which are read back.
    fn updated(text: &str, change: impl FnOnce(&mut Table)) -> String {
        let before = toml::from_str::<Table>(text).expect("a table");
        let mut after = before.clone();
        change(&mut after);
        let mut document = text.parse::<DocumentMut>().expect("a document");
        update(document.as_table_mut(), &before, &after);
        let text = document.to_string();
        assert_eq!(toml::from_str::<Table>(&text).expect("a table"), after, "{text}");
        text
    }

    fn list<'a>(table: &'a mut Table, name: &str) -> &'a mut Vec<Value> {
        table[name].as_array_mut().expect("a list")
    }

    #[test]
    fn what_does_not_change_stays_as_it_was_written() {
        let text = "# Lighter.\nhealth   = 150 # of 200\nspeed = 2\n\n[jump]\n# High.\nspeed = 3\n";
        let changed = updated(text, |table| {
            table["health"] = 170.into();
            table["jump"]
                .as_table_mut()
                .expect("a table")
                .insert("ticks".to_owned(), 4.into());
            table.remove("speed");
        });
        assert_eq!(
            changed,
            "# Lighter.\nhealth   = 170 # of 200\n\n[jump]\n# High.\nspeed = 3\nticks = 4\n"
        );
    }

    #[test]
    fn a_line_comes_or_goes_in_a_list() {
        let text = "steps = [\n    # The first one.\n    { act = \"show\", seat = 0 },\n    \
                    { act = \"say\", seat = 0, text = \"Hello\\nyou\" },\n]\n";
        let step = |text: &str| Value::Table(toml::from_str(text).expect("a step"));
        let longer = updated(text, |table| {
            list(table, "steps").insert(1, step("act = 'wait'\nticks = 5"))
        });
        assert_eq!(
            longer,
            "steps = [\n    # The first one.\n    { act = \"show\", seat = 0 },\n    \
             { act = \"wait\", ticks = 5 },\n    { act = \"say\", seat = 0, text = \"Hello\\nyou\" },\n]\n"
        );
        let changed = updated(text, |table| {
            list(table, "steps")[0]
                .as_table_mut()
                .expect("a step")
                .insert("seat".to_owned(), 3.into());
        });
        assert_eq!(changed, text.replacen("seat = 0", "seat = 3", 1));
        updated(text, |table| {
            list(table, "steps").remove(1);
        });
    }

    #[test]
    fn a_short_list_stays_on_its_line() {
        let text = "strengths = [2, 5, 4]\n";
        assert_eq!(
            updated(text, |table| list(table, "strengths")[1] = 7.into()),
            "strengths = [2, 7, 4]\n"
        );
        assert_eq!(
            updated(text, |table| list(table, "strengths").insert(0, 1.into())),
            "strengths = [1, 2, 5, 4]\n"
        );
        assert_eq!(
            updated(text, |table| {
                list(table, "strengths").remove(0);
            }),
            "strengths = [5, 4]\n"
        );
    }

    #[test]
    fn tables_with_titles_keep_their_order() {
        let text = "[[teams]]\nname = \"a\"\n\n[teams.start]\nx = 1\n\n[[teams]]\nname = \"b\"\n\
                    waves = [[{ act = \"send\" }]]\n\n[end]\nmusic = 3\n";
        let team = "name = 'c'\nwaves = [[{ act = 'send' }, { act = 'watch' }]]";
        let team = Value::Table(toml::from_str(team).expect("a team"));
        let longer = updated(text, |table| list(table, "teams").insert(1, team));
        let place = |name: &str| longer.find(name).expect("a team");
        assert!(place("\"a\"") < place("\"c\"") && place("\"c\"") < place("\"b\""));
        assert!(place("\"b\"") < place("[end]"));
        updated(text, |table| {
            list(table, "teams").remove(0);
        });
        updated(text, |table| {
            list(table, "teams")[1]
                .as_table_mut()
                .expect("a team")
                .insert("name".to_owned(), "z".into());
        });
    }

    #[test]
    fn a_value_can_become_anything_else() {
        let text = "speed = 1\nnames = [\"a\"]\n[jump]\nspeed = 2\n";
        updated(text, |table| {
            table["speed"] = Value::Table(toml::from_str("usual = 1\nnames = ['a']").expect("a table"));
            table["names"] = Value::Array(Vec::new());
            table["jump"] = 3.into();
        });
    }
}
