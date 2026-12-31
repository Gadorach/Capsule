use toml::{Table, Value};

use super::merge::{ADD_FIELD, FILE_DETAILS, FILE_FIELD, additions, is_removal};

/// Completes changes that are not merged into anything yet with those that come after them.
///
/// Merging the outcome is the same as merging both of them, unless the second ones put something in the place of a table that the first ones take away.
/// What the table had that they do not name comes back then.
pub fn compose(first: &mut Table, then: Table) {
    if then.contains_key(FILE_FIELD) {
        for detail in FILE_DETAILS {
            first.remove(detail);
        }
    }
    for (field, change) in then {
        let change = match (first.remove(&field), change) {
            (Some(Value::Table(before)), Value::Table(change)) => {
                Value::Table(composed_tables(before, change))
            }
            (Some(Value::Array(before)), Value::Table(change)) => match additions(&change) {
                Some(added) => Value::Array([before.as_slice(), added.as_slice()].concat()),
                None => Value::Table(change),
            },
            (_, change) => change,
        };
        first.insert(field, change);
    }
}

fn composed_tables(before: Table, change: Table) -> Table {
    if let Some((asked, added)) = additions(&before).zip(additions(&change)) {
        let items = [asked.as_slice(), added.as_slice()].concat();
        return Table::from_iter([(ADD_FIELD.to_owned(), Value::Array(items))]);
    }
    if is_removal(&before) || is_removal(&change) {
        return change;
    }
    let mut both = before;
    compose(&mut both, change);
    both
}

#[cfg(test)]
mod tests {
    use super::super::merge;
    use super::*;

    fn table(text: &str) -> Table {
        toml::from_str(text).expect("valid table")
    }

    /// Merges two sets of changes one after the other, then together, and gives what they make together.
    fn composed(base: &str, first: &str, then: &str) -> Table {
        let (mut one_by_one, mut together) = (table(base), table(base));
        merge(&mut one_by_one, table(first));
        merge(&mut one_by_one, table(then));
        let mut both = table(first);
        compose(&mut both, table(then));
        merge(&mut together, both.clone());
        assert_eq!(together, one_by_one);
        both
    }

    #[test]
    fn changes_complete_each_other() {
        let base = "a = 1\n[gear]\nplace = [1, 2]\nsize = 3";
        assert_eq!(
            composed(base, "[gear]\nsize = 4", "b = 5\n[gear]\nplace = [0, 0]"),
            table("b = 5\n[gear]\nsize = 4\nplace = [0, 0]")
        );
    }

    #[test]
    fn what_is_taken_away_stays_so() {
        let base = "[gear]\nsize = 3\n[wheel]\nsize = 1";
        let removed = "[gear]\nremove = true";
        assert_eq!(composed(base, "[gear]\nsize = 4", removed), table(removed));
        assert_eq!(
            composed(base, removed, "[wheel]\nsize = 2"),
            table("[gear]\nremove = true\n[wheel]\nsize = 2")
        );
    }

    #[test]
    fn what_is_taken_away_can_come_back() {
        let mut both = table("[gear]\nremove = true");
        compose(&mut both, table("[gear]\nsize = 3"));
        assert_eq!(both, table("[gear]\nsize = 3"));
    }

    #[test]
    fn lists_are_completed_or_replaced() {
        assert_eq!(
            composed("ids = [1]", "ids = { add = [2] }", "ids = { add = [3] }"),
            table("ids = { add = [2, 3] }")
        );
        assert_eq!(
            composed("ids = [1]", "ids = [2]", "ids = { add = [3] }"),
            table("ids = [2, 3]")
        );
        assert_eq!(
            composed("ids = [1]", "ids = { add = [2] }", "ids = [4]"),
            table("ids = [4]")
        );
    }

    #[test]
    fn another_file_keeps_nothing_of_the_first_one() {
        let base = "[model]\nfile = 'a.pzz'\nentry = 3";
        assert_eq!(
            composed(base, "[model]\nentry = 4", "[model]\nfile = 'b.pzz'"),
            table("[model]\nfile = 'b.pzz'")
        );
    }
}
