use std::iter;

use toml::{Table, Value};
use toml_edit::{Array, ArrayOfTables, InlineTable, Item, Key, RawString};

/// Most letters of a line that has several values.
pub(super) const WIDEST_LINE: usize = 110;
/// What comes before a line inside a list.
const INDENTATION: &str = "    ";
/// Fewest lines from which a text is written on several of them.
const FEWEST_LINES: usize = 3;

/// A value as somebody would write it by hand: a table with a title, or a list with an item by line.
pub(super) fn item(value: &Value) -> Item {
    match value {
        Value::Table(table) => Item::Table(titled_table(table)),
        Value::Array(items) if deserves_titles(items) => {
            let tables = items.iter().filter_map(Value::as_table).map(titled_table);
            Item::ArrayOfTables(tables.collect::<ArrayOfTables>())
        }
        Value::String(text) if text.lines().count() >= FEWEST_LINES => Item::Value(text.as_str().into()),
        value => Item::Value(inline(value, 0)),
    }
}

/// A table with its simple values first, then its own tables.
fn titled_table(table: &Table) -> toml_edit::Table {
    let mut titled = toml_edit::Table::new();
    for (name, value) in table {
        titled.insert(name, item(value));
    }
    let has_titles_only = titled.iter().all(|(_, item)| !item.is_value());
    titled.set_implicit(has_titles_only && !titled.is_empty());
    titled
}

/// Whether the tables of a list are too deep to have a line each.
fn deserves_titles(items: &[Value]) -> bool {
    let holds_lists = |table: &Table| table.values().any(is_deep);
    !items.is_empty()
        && items.iter().all(Value::is_table)
        && items.iter().filter_map(Value::as_table).any(holds_lists)
}

fn is_deep(value: &Value) -> bool {
    matches!(value, Value::Array(items) if items.iter().any(|item| match item {
        Value::Array(items) => items.iter().any(Value::is_table),
        Value::Table(table) => table.values().any(|value| matches!(value, Value::Array(_) | Value::Table(_))),
        _ => false,
    }))
}

/// A value without any title, the lines inside it being at a depth.
fn inline(value: &Value, depth: usize) -> toml_edit::Value {
    match value {
        Value::Boolean(value) => (*value).into(),
        Value::Integer(value) => (*value).into(),
        Value::Float(value) => shortest(*value).into(),
        Value::Datetime(value) => (*value).into(),
        Value::String(text) => one_line(text),
        Value::Table(table) => {
            let entries = table
                .iter()
                .map(|(name, value)| (Key::new(name), inline(value, depth)));
            toml_edit::Value::InlineTable(entries.collect::<InlineTable>())
        }
        Value::Array(items) => toml_edit::Value::Array(list(items, depth)),
    }
}

/// The shortest number that is read as another one, by who has numbers of its precision.
fn shortest(number: f64) -> f64 {
    let single = number as f32;
    let is_single = f64::from(single) == number;
    let short = is_single.then(|| single.to_string().parse().ok()).flatten();
    short.unwrap_or(number)
}

/// A text on one line, its own lines being told by a mark.
fn one_line(text: &str) -> toml_edit::Value {
    let mut quoted = String::from('"');
    for letter in text.chars() {
        match letter {
            '\n' => quoted.push_str("\\n"),
            '\t' => quoted.push_str("\\t"),
            '"' | '\\' => quoted.extend(['\\', letter]),
            letter if letter.is_control() => quoted.push_str(&format!("\\u{:04X}", u32::from(letter))),
            letter => quoted.push(letter),
        }
    }
    quoted.push('"');
    quoted.parse().unwrap_or_else(|_| text.into())
}

/// A list on one line when it is short, otherwise with a line for each table, or with lines that are full.
fn list(items: &[Value], depth: usize) -> Array {
    let mut list = items
        .iter()
        .map(|item| inline(item, depth + 1))
        .collect::<Array>();
    let holds_tables = items.iter().any(|item| match item {
        Value::Table(_) => true,
        Value::Array(items) => items
            .iter()
            .any(|item| matches!(item, Value::Table(_) | Value::Array(_))),
        _ => false,
    });
    let is_simple = |value: &Value| !matches!(value, Value::Array(_) | Value::Table(_));
    let is_alone = matches!(items, [Value::Table(table)] if depth > 0 && table.values().all(is_simple));
    if (!holds_tables || is_alone) && list.to_string().len() <= WIDEST_LINE {
        return list;
    }
    let line = |depth: usize| -> String {
        iter::once("\n")
            .chain(iter::repeat_n(INDENTATION, depth))
            .collect()
    };
    let mut width = WIDEST_LINE;
    for value in list.iter_mut() {
        let length = value.to_string().trim().len();
        width += length + ", ".len();
        let starts_line = holds_tables || width > WIDEST_LINE;
        if starts_line {
            width = length;
        }
        let before = if starts_line {
            line(depth + 1)
        } else {
            " ".to_owned()
        };
        value.decor_mut().set_prefix(before);
        value.decor_mut().set_suffix("");
    }
    list.set_trailing(RawString::from(line(depth)));
    list.set_trailing_comma(true);
    list
}

#[cfg(test)]
mod tests {
    use toml_edit::DocumentMut;

    use super::*;

    /// What is written for a table, once it is certain that it is read back.
    fn written(table: &Table) -> String {
        let mut document = DocumentMut::new();
        for (name, value) in table {
            document.insert(name, item(value));
        }
        let text = document.to_string();
        assert_eq!(&toml::from_str::<Table>(&text).expect("a table"), table, "{text}");
        text
    }

    #[test]
    fn a_table_is_written_as_somebody_would() {
        let text = "\
place = 3
unlock = [
    [{ test = \"won\", mission = \"mission_002\" }],
]
before = [
    { act = \"show\", seat = 0 },
    { act = \"say\", text = { en = \"Hello\\nyou\", fr = \"Bonjour\" } },
]

[title]
en = \"Duel\"

[[teams]]
waves = [
    [
        { act = \"send\", start = { place = [1.0, 2.5, -3.0] } },
    ],
]
";
        let table = toml::from_str::<Table>(text).expect("a table");
        assert_eq!(written(&table), text);
    }

    #[test]
    fn a_number_has_the_digits_it_needs() {
        for (number, written) in [
            (f64::from(0.1_f32), 0.1),
            (f64::from(-54.6565_f32), -54.6565),
            (0.123_456_789_012, 0.123_456_789_012),
            (0.5, 0.5),
            (1.0e30, 1.0e30),
        ] {
            assert_eq!(shortest(number), written);
        }
        assert!(shortest(f64::NAN).is_nan());
    }

    #[test]
    fn a_long_list_has_full_lines() {
        let numbers = (0..60).map(Value::Integer).collect::<Vec<_>>();
        let text = written(&Table::from_iter([("numbers".to_owned(), Value::Array(numbers))]));
        assert!(text.lines().count() > 3, "{text}");
        assert!(
            text.lines()
                .all(|line| line.len() <= WIDEST_LINE + INDENTATION.len() + 1),
            "{text}"
        );
    }

    #[test]
    fn every_letter_can_be_written() {
        let text = "a \"quoted\" \\ tab\t and \u{1} é";
        let steps = Value::Array(vec![Value::Table(Table::from_iter([(
            "text".to_owned(),
            text.into(),
        )]))]);
        written(&Table::from_iter([
            ("steps".to_owned(), steps),
            ("story".to_owned(), "one\ntwo\nthree \\ \"four\"".into()),
            ("a name".to_owned(), true.into()),
        ]));
    }
}
