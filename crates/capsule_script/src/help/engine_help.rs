use std::any::type_name;
use std::collections::BTreeMap;

use rhai::{Array, Engine, FLOAT, FuncInfo, INT, Map};

use super::{FunctionHelp, FunctionOrigin, FunctionUse, ParameterHelp};

/// What the name of the function that reads a field begins with.
const READ: &str = "get$";
/// What the name of the function that changes a field begins with.
const CHANGE: &str = "set$";
/// What the name of a function no script can call has.
const HIDDEN: char = '$';
/// The type that can be anything.
const ANYTHING: &str = "Dynamic";
const COMMENT_MARKS: [&str; 5] = ["///", "/**", "*/", "//!", "*"];
/// What begins the parts of a comment that say more, about errors or about examples.
const PART: char = '#';
/// The part of the comment of a function that a script should not use any more.
const DEPRECATED: &str = "# Deprecated API";
/// How the engine names what a function that can fail gives.
const ANSWERS: [&str; 2] = ["Result<", "RhaiResultOf<"];
/// The type of what a function that can fail gives when it can be anything.
const ANSWER: &str = "RhaiResult";

/// Every function and every field an engine gives to its scripts, by name.
///
/// They come with the comments they were given with.
#[must_use]
pub fn engine_help(engine: &Engine) -> Vec<FunctionHelp> {
    let own = engine.collect_fn_metadata(None, |info| described(engine, &info, FunctionOrigin::Game), false);
    let all = engine.collect_fn_metadata(
        None,
        |info| described(engine, &info, FunctionOrigin::Language),
        true,
    );
    let mut known = BTreeMap::new();
    // A function of the game replaces the one the language has for the same types.
    for help in own.into_iter().chain(all) {
        let kinds: Vec<_> = help.parameters.iter().map(|one| one.kind.clone()).collect();
        let key = (help.name.clone(), help.written, kinds);
        known.entry(key).or_insert(help);
    }
    let changed: Vec<_> = known
        .keys()
        .filter(|key| key.1 == FunctionUse::Change)
        .cloned()
        .collect();
    for (name, _, kinds) in changed {
        // A field that can be changed is told once.
        let read = kinds.first().cloned().into_iter().collect();
        known.remove(&(name, FunctionUse::Read, read));
    }
    known.into_values().collect()
}

fn described(engine: &Engine, info: &FuncInfo, origin: FunctionOrigin) -> Option<FunctionHelp> {
    let function = info.metadata;
    let name = function.name.as_str();
    let (name, written) = if let Some(field) = name.strip_prefix(READ) {
        (field, FunctionUse::Read)
    } else if let Some(field) = name.strip_prefix(CHANGE) {
        (field, FunctionUse::Change)
    } else {
        (name, FunctionUse::Call)
    };
    let is_word = !name.contains(HIDDEN) && name.starts_with(|first: char| first.is_ascii_alphabetic());
    let is_deprecated = function
        .comments
        .iter()
        .any(|comment| comment.contains(DEPRECATED));
    if !is_word || is_deprecated || !info.namespace.is_empty() {
        return None;
    }
    let parameters = function.params_info.iter().map(|parameter| {
        let (name, kind) = parameter.split_once(':').unwrap_or((parameter, ""));
        ParameterHelp {
            name: name
                .trim()
                .trim_start_matches("mut ")
                .trim_matches('_')
                .to_owned(),
            kind: kind_of(engine, kind),
        }
    });
    let parameters: Vec<_> = parameters.collect();
    if parameters.iter().any(|parameter| is_foreign(&parameter.kind)) {
        return None;
    }
    Some(FunctionHelp {
        name: name.to_owned(),
        written,
        gives: match written {
            FunctionUse::Change => parameters
                .last()
                .map_or_else(String::new, |value| value.kind.clone()),
            FunctionUse::Read | FunctionUse::Call => kind_of(engine, &function.return_type),
        },
        parameters,
        comment: comment(&function.comments),
        origin,
    })
}

/// The name the scripts know a type by, nothing being told of one that can be anything or that they cannot name.
fn kind_of(engine: &Engine, name: &str) -> String {
    let name = name.trim().trim_start_matches("&mut ");
    let inner = ANSWERS.iter().find_map(|answer| name.strip_prefix(answer));
    let name = inner.map_or(name, |inner| inner.split([',', '>']).next().unwrap_or(inner));
    let name = match name.trim() {
        "INT" => type_name::<INT>(),
        "FLOAT" => type_name::<FLOAT>(),
        "Array" => type_name::<Array>(),
        "Map" => type_name::<Map>(),
        name => name,
    };
    let known = engine.map_type_name(name);
    let is_generic = known.contains('<');
    let known = known.rsplit("::").next().unwrap_or(known);
    let is_unknown = [ANYTHING, ANSWER, "()", "?"].contains(&known) || is_generic;
    if is_unknown {
        String::new()
    } else {
        known.to_owned()
    }
}

/// Whether the values of a type are numbers no script can make.
fn is_foreign(kind: &str) -> bool {
    let is_number = kind.starts_with(['i', 'u', 'f']) && kind.ends_with(|last: char| last.is_ascii_digit());
    is_number && kind != type_name::<INT>() && kind != type_name::<FLOAT>()
}

/// What a comment begins with, without its marks.
fn comment(comments: &[impl AsRef<str>]) -> String {
    let lines = comments.iter().flat_map(|comment| comment.as_ref().lines());
    let lines = lines.map(|line| {
        let line = line.trim();
        let line = COMMENT_MARKS
            .iter()
            .find_map(|mark| line.strip_prefix(mark))
            .unwrap_or(line);
        line.trim_end_matches("*/").trim()
    });
    let lines: Vec<_> = lines.take_while(|line| !line.starts_with(PART)).collect();
    lines.join("\n").trim().to_owned()
}

#[cfg(test)]
mod tests {
    use rhai::Dynamic;

    use super::*;
    use crate::engine::{DescribedFunctions, portable_engine};

    #[derive(Debug, Clone)]
    struct Lamp;

    fn helps() -> Vec<FunctionHelp> {
        let mut engine = portable_engine();
        engine
            .register_type_with_name::<Lamp>("Lamp")
            .describe_get("lit", "Whether it is lit.", |_: &mut Lamp| true)
            .describe_set("lit", "Whether it is lit.", |_: &mut Lamp, _: bool| {})
            .describe_fn("lamp", ["name"], "A lamp.\nIt is off.", |_: &str| Lamp)
            .describe_fn(
                "light",
                ["lamp", "value"],
                "Gives a value.",
                |_: &mut Lamp, _: Dynamic| {},
            );
        engine_help(&engine)
    }

    fn named(name: &str) -> Vec<FunctionHelp> {
        let helps = helps().into_iter();
        helps.filter(|help| help.name == name).collect()
    }

    #[test]
    fn a_function_of_the_game_comes_with_its_names_and_its_comment() {
        let [lamp] = named("lamp").try_into().expect("a function");
        assert_eq!(lamp.signature().0, "string.lamp() -> Lamp");
        assert_eq!(lamp.parameters[0].name, "name");
        assert_eq!(lamp.comment, "A lamp.\nIt is off.");
        assert_eq!(lamp.origin, FunctionOrigin::Game);
    }

    #[test]
    fn what_can_be_anything_has_no_type() {
        let [light] = named("light").try_into().expect("a function");
        assert_eq!(light.signature().0, "Lamp.light(value)");
    }

    #[test]
    fn a_field_that_can_be_changed_is_told_once() {
        let [lit] = named("lit").try_into().expect("a field");
        assert_eq!(
            (lit.written, lit.owner(), lit.gives.as_str()),
            (FunctionUse::Change, "Lamp", "bool")
        );
    }

    #[test]
    fn a_function_of_the_language_has_only_types_that_scripts_have() {
        let sorted = named("sort");
        assert!(sorted.iter().any(|help| help.signature().0 == "array.sort()"));
        assert!(
            sorted
                .iter()
                .all(|help| !help.comment.is_empty() && !help.comment.contains(PART))
        );
        let kinds = |name| {
            named(name)
                .into_iter()
                .map(|help| help.owner().to_owned())
                .collect::<Vec<_>>()
        };
        assert_eq!(kinds("abs"), [type_name::<FLOAT>(), type_name::<INT>()]);
        assert_eq!(named("sine").len(), 2);
    }
}
