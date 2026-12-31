use std::collections::BTreeMap;

use toml::Value;

use super::{
    CallHelp, Closeness, Dictionary, KnownValue, PathPart, ScriptPath, Spot, SpotPlace, Suggestion,
    SuggestionKind,
};
use crate::help::{FunctionHelp, FunctionUse};
use crate::link::ScriptFamily;
use crate::source::{THIS, Word, WordKind, enclosing_pair};

/// How many variables are followed from one to the next to know what a value is.
const FOLLOWED: usize = 6;
/// Longest value that is told, in letters.
const LONGEST_VALUE: usize = 60;
const CUT: &str = "\u{2026}";
/// Words from a value to the name of its member, the point being between them.
const TO_MEMBER: usize = 2;
/// Words from a name to what it is given, the sign being between them.
const TO_VALUE: usize = 2;

/// Tells what can be written in a script, and what its words are.
#[derive(Debug, Clone, Copy)]
pub struct Completer<'a> {
    /// The script.
    pub script: &'a str,
    /// Its words.
    pub words: &'a [Word],
    /// Its functions, and those of the scripts it uses.
    pub family: &'a ScriptFamily,
    /// What it is given.
    pub dictionary: &'a Dictionary,
}

impl<'a> Completer<'a> {
    /// What can be written at a spot, the closest to what is already written coming first.
    #[must_use]
    pub fn suggestions(&self, spot: &Spot) -> Vec<Suggestion> {
        let written = spot.written(self.script);
        let known = match spot.place {
            SpotPlace::Name => self.names(spot),
            SpotPlace::Member(point) => self.members(point, spot),
            SpotPlace::Text { function, index } => self.texts(function, index),
        };
        let ranked = known.into_iter().filter_map(|(text, kind)| {
            let rank = Closeness::of(&text, written)?;
            Some((rank, Suggestion { text, kind }))
        });
        let mut ranked: Vec<_> = ranked.collect();
        ranked.sort_by_key(|(rank, _)| *rank);
        ranked.into_iter().map(|(_, suggestion)| suggestion).collect()
    }

    /// What to know about the function or the field whose name is a word.
    #[must_use]
    pub fn functions_at(&self, index: usize) -> Vec<FunctionHelp> {
        let Some(word) = self.words.get(index).filter(|word| word.kind == WordKind::Name) else {
            return Vec::new();
        };
        let name = word.text(self.script);
        let is_called = self.is_symbol(index + 1, '(');
        let point = index.checked_sub(1).filter(|&point| self.is_symbol(point, '.'));
        let owner = point.map(|point| self.value_before(point));
        let scripted = self.family.named(name).filter(|_| is_called);
        let scripted = scripted.map(|(script, function)| FunctionHelp::scripted(function, script));
        let scripted: Vec<_> = scripted.collect();
        let is_typed = matches!(owner, Some(KnownValue::Type(_)));
        if !scripted.is_empty() && !is_typed {
            return scripted;
        }
        let known = self.dictionary.named(name);
        let known = known.filter(|help| (help.written == FunctionUse::Call) == is_called);
        let known: Vec<_> = known.collect();
        let of_owner = |help: &&&FunctionHelp| match owner {
            Some(KnownValue::Type(kind)) => help.owner() == kind,
            Some(_) => true,
            None => is_called,
        };
        let owned: Vec<_> = known.iter().filter(of_owner).copied().cloned().collect();
        match (owned.is_empty(), scripted.is_empty()) {
            // The functions of a script can be called on any value.
            (true, false) => scripted,
            // The value only has the name of a type.
            (true, true) if is_typed => known.into_iter().cloned().collect(),
            _ => owned,
        }
    }

    /// What the content of the game tells of the value whose last name is a word.
    #[must_use]
    pub fn value_at(&self, index: usize) -> Option<String> {
        let is_name = |word: &&Word| word.kind == WordKind::Name;
        self.words.get(index).filter(is_name)?;
        let known = if index
            .checked_sub(1)
            .is_some_and(|point| self.is_symbol(point, '.'))
        {
            let path = ScriptPath::before(self.script, self.words, index + 1)?;
            self.follow(&path, self.words[index].start, FOLLOWED)
        } else {
            self.variable(
                self.words[index].text(self.script),
                self.words[index].start,
                FOLLOWED,
            )
        };
        match known {
            KnownValue::Content(value) => Some(told(value)),
            KnownValue::Type(kind) => Some(kind.to_owned()),
            KnownValue::Unknown | KnownValue::This => None,
        }
    }

    /// The function that is being given something at a position.
    #[must_use]
    pub fn call_at(&self, position: usize) -> Option<CallHelp> {
        let (bracket, index) = enclosing_pair(self.script, self.words, position)?;
        let function = bracket.checked_sub(1).filter(|_| self.is_symbol(bracket, '('))?;
        let functions = self.functions_at(function);
        (!functions.is_empty()).then_some(CallHelp { functions, index })
    }

    fn is_symbol(&self, index: usize, symbol: char) -> bool {
        let word = self.words.get(index);
        word.is_some_and(|word| word.is_symbol(self.script, symbol))
    }

    /// The variables of the function that is being written, and every function that is called without any value before.
    fn names(&self, spot: &Spot) -> BTreeMap<String, SuggestionKind> {
        let mut known = BTreeMap::new();
        let around = self.family.own.around(spot.range.start);
        let range = around.map_or(0..self.script.len(), |function| function.range.clone());
        for (index, word) in self.words.iter().enumerate() {
            let is_here = range.contains(&word.start) && word.start != spot.range.start;
            let is_word = matches!(word.kind, WordKind::Name | WordKind::Keyword);
            let is_member = index
                .checked_sub(1)
                .is_some_and(|point| self.is_symbol(point, '.'));
            if is_here && is_word && !is_member {
                known.insert(word.text(self.script).to_owned(), SuggestionKind::Word);
            }
        }
        if let Some(function) = around {
            known.extend(
                function
                    .parameters
                    .iter()
                    .map(|name| (name.clone(), SuggestionKind::Word)),
            );
        }
        let free = self.dictionary.free().cloned();
        add_functions(&mut known, self.family.helps().into_iter().chain(free));
        known
    }

    /// The fields and the functions of the value before a point.
    fn members(&self, point: usize, spot: &Spot) -> BTreeMap<String, SuggestionKind> {
        let mut known = BTreeMap::new();
        let owner = self.value_before(point);
        match owner {
            KnownValue::Content(Value::Table(table)) => {
                let values = table
                    .iter()
                    .map(|(name, value)| (name.clone(), SuggestionKind::Value(told(value))));
                known.extend(values);
            }
            KnownValue::Type(kind) => {
                let own = self
                    .dictionary
                    .functions
                    .iter()
                    .filter(|help| help.owner() == kind);
                add_functions(&mut known, own.cloned());
            }
            KnownValue::This => {
                self.add_members(&mut known, spot, Some(THIS));
                let fields = self
                    .dictionary
                    .fields
                    .iter()
                    .filter(|((owner, _), _)| owner == THIS);
                known.extend(
                    fields.map(|((_, name), value)| (name.clone(), SuggestionKind::Value(told(value)))),
                );
                add_functions(&mut known, self.family.methods());
            }
            KnownValue::Unknown | KnownValue::Content(_) => {
                self.add_members(&mut known, spot, None);
                let given = self.dictionary.functions.iter().filter(|help| help.is_of_value());
                add_functions(&mut known, given.cloned().chain(self.family.methods()));
            }
        }
        known
    }

    /// Adds the fields the script already uses, of a value or of any of them.
    fn add_members(&self, known: &mut BTreeMap<String, SuggestionKind>, spot: &Spot, owner: Option<&str>) {
        for index in TO_MEMBER..self.words.len() {
            let word = &self.words[index];
            let is_member = word.kind == WordKind::Name && self.is_symbol(index - 1, '.');
            let is_of_owner =
                owner.is_none_or(|owner| self.words[index - TO_MEMBER].text(self.script) == owner);
            if is_member && is_of_owner && word.start != spot.range.start {
                known.insert(word.text(self.script).to_owned(), SuggestionKind::Word);
            }
        }
    }

    /// The texts a function can be given, by the names its parameters have.
    fn texts(&self, function: usize, index: usize) -> BTreeMap<String, SuggestionKind> {
        let is_member = function
            .checked_sub(1)
            .is_some_and(|point| self.is_symbol(point, '.'));
        let functions = self.functions_at(function);
        let parameters = functions.iter().filter_map(|help| {
            let is_after = is_member && help.is_of_value();
            help.parameters.get(index + usize::from(is_after))
        });
        let texts = parameters.filter_map(|parameter| self.dictionary.names.get(&parameter.name));
        texts
            .flatten()
            .map(|text| (text.clone(), SuggestionKind::Text))
            .collect()
    }

    /// What is known of the value before a point.
    fn value_before(&self, point: usize) -> KnownValue<'a> {
        let path = ScriptPath::before(self.script, self.words, point);
        let position = self.words[point].start;
        path.map_or(KnownValue::Unknown, |path| self.follow(&path, position, FOLLOWED))
    }

    /// What is known of the value a path leads to, `depth` other variables being followed at most.
    fn follow(&self, path: &ScriptPath<'a>, position: usize, depth: usize) -> KnownValue<'a> {
        let mut known = KnownValue::Unknown;
        for (index, part) in path.parts.iter().enumerate() {
            known = match *part {
                PathPart::Field(name) if index == 0 => self.variable(name, position, depth),
                PathPart::Field(name) => self.field(known, name, position, depth),
                PathPart::Call(name, text) => self.result(known, name, text, index == 0),
                PathPart::Index(text) => match (known, text) {
                    (KnownValue::Content(Value::Array(values)), _) => {
                        values.first().map_or(KnownValue::Unknown, KnownValue::Content)
                    }
                    (_, Some(name)) => self.field(known, name, position, depth),
                    (_, None) => KnownValue::Unknown,
                },
            };
        }
        known
    }

    /// What a variable holds: what it is given last before a position, or the type it is named after.
    fn variable(&self, name: &'a str, position: usize, depth: usize) -> KnownValue<'a> {
        if name == THIS {
            return KnownValue::This;
        }
        let before = self.words.partition_point(|word| word.start < position);
        let around = self
            .family
            .own
            .around(position)
            .map_or(0, |function| function.range.start);
        let mut given = (0..before)
            .rev()
            .take_while(|&index| self.words[index].start >= around);
        let given = given.find(|&index| {
            let is_member = index
                .checked_sub(1)
                .is_some_and(|point| self.is_symbol(point, '.'));
            !is_member && self.words[index].is_name(self.script, name) && self.is_given(index)
        });
        let known = given.map_or(KnownValue::Unknown, |index| self.given_to(index, depth));
        if known != KnownValue::Unknown {
            return known;
        }
        let kinds = self.dictionary.functions.iter().map(FunctionHelp::owner);
        let mut kinds = kinds.filter(|kind| !kind.is_empty() && kind.eq_ignore_ascii_case(name));
        kinds.next().map_or(KnownValue::Unknown, KnownValue::Type)
    }

    /// Whether a name is before the sign that gives it a value.
    fn is_given(&self, index: usize) -> bool {
        self.is_symbol(index + 1, '=') && !self.is_symbol(index + TO_VALUE, '=')
    }

    /// What is known of the value given to the name at a position.
    fn given_to(&self, index: usize, depth: usize) -> KnownValue<'a> {
        let path = ScriptPath::read(self.script, self.words, index + TO_VALUE);
        let path = path.filter(|path| self.is_symbol(path.end, ';'));
        let (Some(path), Some(depth)) = (path, depth.checked_sub(1)) else {
            return KnownValue::Unknown;
        };
        self.follow(&path, self.words[index].start, depth)
    }

    fn field(&self, owner: KnownValue<'a>, name: &str, position: usize, depth: usize) -> KnownValue<'a> {
        let told = |owner: &str| {
            let fields = &self.dictionary.fields;
            fields
                .get(&(owner.to_owned(), name.to_owned()))
                .map(KnownValue::Content)
        };
        match owner {
            KnownValue::Content(value) => value.get(name).map_or(KnownValue::Unknown, KnownValue::Content),
            KnownValue::Type(kind) => told(kind).unwrap_or_else(|| self.gives(kind, name)),
            KnownValue::This => told(THIS).unwrap_or_else(|| self.remembered(name, position, depth)),
            KnownValue::Unknown => KnownValue::Unknown,
        }
    }

    /// What the script gives to a field of `this`, wherever it does.
    fn remembered(&self, name: &str, position: usize, depth: usize) -> KnownValue<'a> {
        let mut given = (TO_MEMBER..self.words.len()).filter(|&index| {
            self.words[index].start != position
                && self.words[index].is_name(self.script, name)
                && self.is_symbol(index - 1, '.')
                && self.words[index - TO_MEMBER].text(self.script) == THIS
                && self.is_given(index)
        });
        given
            .next()
            .map_or(KnownValue::Unknown, |index| self.given_to(index, depth))
    }

    /// What a function gives, `is_first` telling that no value is before it.
    fn result(
        &self,
        owner: KnownValue<'a>,
        name: &str,
        text: Option<&str>,
        is_first: bool,
    ) -> KnownValue<'a> {
        let told = text.and_then(|text| self.dictionary.results.get(&(name.to_owned(), text.to_owned())));
        match (told, owner) {
            (Some(value), _) => KnownValue::Content(value),
            (None, KnownValue::Type(kind)) => self.gives(kind, name),
            (None, _) if is_first => KnownValue::Unknown,
            (None, _) => {
                let mut kinds = self.dictionary.named(name).map(|help| help.gives.as_str());
                let first = kinds.next().unwrap_or_default();
                self.typed(if kinds.all(|kind| kind == first) {
                    first
                } else {
                    ""
                })
            }
        }
    }

    /// What a function or a field of a type gives.
    fn gives(&self, kind: &str, name: &str) -> KnownValue<'a> {
        let mut named = self.dictionary.named(name).filter(|help| help.owner() == kind);
        named
            .next()
            .map_or(KnownValue::Unknown, |help| self.typed(&help.gives))
    }

    /// A type, when its values have something to write after them.
    fn typed(&self, kind: &'a str) -> KnownValue<'a> {
        let is_known = !kind.is_empty() && self.dictionary.has_type(kind);
        if is_known {
            KnownValue::Type(kind)
        } else {
            KnownValue::Unknown
        }
    }
}

/// Adds functions by name, those of the same name being together.
fn add_functions(
    known: &mut BTreeMap<String, SuggestionKind>,
    functions: impl Iterator<Item = FunctionHelp>,
) {
    let mut named = BTreeMap::<String, Vec<FunctionHelp>>::new();
    for help in functions {
        named.entry(help.name.clone()).or_default().push(help);
    }
    let named = named
        .into_iter()
        .map(|(name, helps)| (name, SuggestionKind::Function(helps)));
    known.extend(named);
}

/// A value on a line, which is cut when it is too long.
fn told(value: &Value) -> String {
    let text = value.to_string();
    match text.char_indices().nth(LONGEST_VALUE) {
        Some((end, _)) => format!("{}{CUT}", &text[..end]),
        None => text,
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use rhai::{Array, Engine};

    use super::*;
    use crate::engine::{DescribedFunctions, portable_engine};
    use crate::help::{FunctionOrigin, engine_help};
    use crate::source::{ScriptOutline, words};

    #[derive(Debug, Clone)]
    struct Screen;

    #[derive(Debug, Clone)]
    struct Layer;

    fn engine() -> Engine {
        let mut engine = portable_engine();
        engine
            .register_type_with_name::<Screen>("Screen")
            .register_type_with_name::<Layer>("Layer")
            .describe_get("values", "The values.", |_: &mut Screen| Array::new())
            .describe_fn("layer", ["screen"], "A new layer.", |_: &mut Screen| Layer)
            .describe_get("sorted", "Whether it is sorted.", |_: &mut Layer| true)
            .describe_set("sorted", "Whether it is sorted.", |_: &mut Layer, _: bool| {})
            .describe_fn(
                "actor",
                ["layer", "scene", "piece"],
                "Shows a piece.",
                |_: &mut Layer, _: &str, _: i64| {},
            )
            .describe_fn("eased", ["tick"], "A share.", |tick: i64| tick);
        engine
    }

    fn dictionary() -> Dictionary {
        let values = "[camera]\nplace = [1, 2]\nspeed = 3\n[[steps]]\nticks = 5".parse::<toml::Table>();
        let field = |owner: &str, name: &str| (owner.to_owned(), name.to_owned());
        let values = Value::Table(values.expect("a table"));
        Dictionary {
            functions: engine_help(&engine()),
            fields: [(field("Screen", "values"), values.clone())].into(),
            results: [(field("table", "menu"), values)].into(),
            names: [("scene".to_owned(), vec!["title".to_owned(), "logo".to_owned()])].into(),
        }
    }

    /// What can be written where `|` is.
    fn suggestions(marked: &str) -> Vec<String> {
        let position = marked.find('|').expect("a mark");
        let script = marked.replace('|', "");
        let words = words(&script);
        let family = ScriptFamily {
            own: Arc::new(ScriptOutline::of_words(&script, &words)),
            shared: Vec::new(),
        };
        let completer = Completer {
            script: &script,
            words: &words,
            family: &family,
            dictionary: &dictionary(),
        };
        let spot = Spot::at(&script, &words, position).expect("a spot");
        let suggestions = completer.suggestions(&spot).into_iter();
        suggestions.map(|suggestion| suggestion.text).collect()
    }

    #[test]
    fn a_value_has_the_functions_of_its_type() {
        assert_eq!(suggestions("fn start(screen) { screen.| }"), ["layer", "values"]);
        let script = "fn start(screen) { let room = screen.layer(); room.| }";
        assert_eq!(suggestions(script), ["actor", "sorted"]);
        let script = "fn start(screen) { this.room = screen.layer(); } fn update(screen) { this.room.so| }";
        assert_eq!(suggestions(script), ["sorted"]);
    }

    #[test]
    fn the_values_of_the_content_are_known() {
        assert_eq!(suggestions("fn start(screen) { screen.values.ca| }"), ["camera"]);
        let script = "fn start(screen) { let values = screen.values; values.camera.| }";
        assert_eq!(suggestions(script), ["place", "speed"]);
        assert_eq!(
            suggestions("fn start(screen) { screen.values.steps[0].| }"),
            ["ticks"]
        );
        assert_eq!(suggestions("fn a() { table(\"menu\").camera.sp| }"), ["speed"]);
    }

    #[test]
    fn a_text_is_one_the_parameter_can_be() {
        let script = "fn start(screen) { let room = screen.layer(); room.actor(\"|\", 1) }";
        assert_eq!(suggestions(script), ["logo", "title"]);
        assert_eq!(suggestions("fn start(room) { room.actor(\"t|\") }"), ["title"]);
    }

    #[test]
    fn a_name_is_a_variable_or_a_function() {
        let script = "fn start(screen) { let easy = 1; ea| } fn easily() {} fn other() { let eat = 2; }";
        assert!(suggestions(script).starts_with(&["eased", "easily", "easy"].map(str::to_owned)));
        assert!(!suggestions(script).contains(&"clear".to_owned()));
        assert!(!suggestions("fn start(screen) { so| }").contains(&"sorted".to_owned()));
    }

    #[test]
    fn what_is_remembered_is_known() {
        let script = "fn start(screen) { this.phase = 1; } fn update(screen) { this.ph| }";
        assert_eq!(suggestions(script), ["phase"]);
    }

    #[test]
    fn a_function_that_uses_this_is_written_after_a_value() {
        let own = "fn goes() { this.x = 1; } fn gone() { 0 }";
        assert_eq!(
            suggestions(&format!("{own} fn start(cat) {{ cat.go| }}")),
            ["goes"]
        );
        assert_eq!(
            suggestions(&format!("{own} fn update() {{ this.go| }}")),
            ["goes"]
        );
    }

    #[test]
    fn a_function_of_the_script_is_known_after_a_value_of_the_game() {
        let script = "fn thin() { this.sorted = true; } fn start(layer) { layer.thin(); layer.actor(); layer.trim(); }";
        let words = words(script);
        let family = ScriptFamily {
            own: Arc::new(ScriptOutline::of_words(script, &words)),
            shared: Vec::new(),
        };
        let completer = Completer {
            script,
            words: &words,
            family: &family,
            dictionary: &dictionary(),
        };
        let told = |name: &str| {
            let mut calls = (0..words.len()).rev();
            let call = calls.find(|&index| words[index].text(script) == name);
            let functions = completer.functions_at(call.expect("a call"));
            Vec::from_iter(functions.into_iter().map(|function| function.origin))
        };
        assert_eq!(told("thin"), [FunctionOrigin::Own]);
        assert_eq!(told("actor"), [FunctionOrigin::Game]);
        assert_eq!(told("trim"), [FunctionOrigin::Language]);
    }
}
