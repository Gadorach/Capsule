//! What helps to write the scripts, used on every script of the game.

use std::collections::BTreeSet;
use std::sync::Arc;

use capsule_content::definition::ScreenDefinition;
use capsule_content::library::ContentLibrary;
use capsule_screen::writing::ScreenWriting;
use capsule_script::completion::{Completer, Dictionary, Spot, SuggestionKind};
use capsule_script::help::FunctionOrigin;
use capsule_script::link::ScriptFamily;
use capsule_script::source::{ScriptOutline, Word, WordKind, words};

use super::screen_run::libraries;

/// What the language itself has under a name that is not a function of it, such as what calls a function by its name.
const LANGUAGE: [&str; 7] = ["Fn", "call", "curry", "print", "debug", "type_of", "is_shared"];

fn family(library: &ContentLibrary, screen: &ScreenDefinition) -> ScriptFamily {
    let shared = screen.uses.iter().map(|id| {
        let outline = ScriptOutline::new(&library.scripts[id].script);
        (id.clone(), Arc::new(outline))
    });
    ScriptFamily {
        own: Arc::new(ScriptOutline::new(&screen.script)),
        shared: shared.collect(),
    }
}

/// The names of the functions a script calls that nothing tells about.
fn unknown_calls(script: &str, family: &ScriptFamily, dictionary: &Dictionary) -> BTreeSet<String> {
    let words = words(script);
    let completer = Completer {
        script,
        words: &words,
        family,
        dictionary,
    };
    let is_symbol = |index: usize, symbol| {
        let word: Option<&Word> = words.get(index);
        word.is_some_and(|word| word.is_symbol(script, symbol))
    };
    let calls = (0..words.len()).filter(|&index| {
        let is_defined = index > 0 && words[index - 1].text(script) == "fn";
        words[index].kind == WordKind::Name && is_symbol(index + 1, '(') && !is_defined
    });
    let unknown = calls.filter(|&index| completer.functions_at(index).is_empty());
    let names = unknown.map(|index| words[index].text(script).to_owned());
    names.filter(|name| !LANGUAGE.contains(&name.as_str())).collect()
}

#[test]
fn every_script_of_the_game_is_read_without_any_fault() {
    for library in libraries() {
        let writing = ScreenWriting::new(&library);
        let screens = library.screens.iter().map(|(id, screen)| (id, &screen.script));
        let shared = library.scripts.iter().map(|(id, shared)| (id, &shared.script));
        for (id, script) in screens.chain(shared) {
            assert_eq!(writing.fault(script), None, "{id}");
            let mut last = 0;
            for word in words(script) {
                let blank = &script[last..word.start];
                assert!(blank.trim().is_empty(), "{id}: `{blank}` is not a word");
                last = word.end;
            }
            assert!(script[last..].trim().is_empty(), "{id}");
            let outline = ScriptOutline::new(script);
            let count = words(script)
                .iter()
                .filter(|word| word.text(script) == "fn")
                .count();
            assert_eq!(outline.functions.len(), count, "{id}");
        }
    }
}

#[test]
fn every_function_a_screen_calls_is_known() {
    for library in libraries() {
        let writing = ScreenWriting::new(&library);
        for (id, screen) in &library.screens {
            let family = family(&library, screen);
            let dictionary = writing.dictionary([screen]);
            let unknown = unknown_calls(&screen.script, &family, &dictionary);
            assert!(unknown.is_empty(), "{id}: {unknown:?}");
        }
    }
}

#[test]
fn every_function_of_the_game_is_told_with_what_it_is_given() {
    let libraries = libraries();
    let Some(library) = libraries.first() else {
        return;
    };
    let dictionary = ScreenWriting::new(library).dictionary(library.screens.values());
    let of_game = dictionary.functions.iter();
    let of_game: Vec<_> = of_game
        .filter(|help| help.origin == FunctionOrigin::Game)
        .collect();
    assert!(!of_game.is_empty());
    let untold = of_game.iter().filter(|help| {
        let is_named = help
            .parameters
            .iter()
            .skip(1)
            .all(|parameter| !parameter.name.is_empty());
        help.comment.is_empty() || !is_named
    });
    let untold: Vec<_> = untold.map(|help| help.signature().0).collect();
    assert!(untold.is_empty(), "{untold:?}");
    let parameters: BTreeSet<_> = of_game
        .iter()
        .flat_map(|help| help.parameters.iter().map(|parameter| parameter.name.as_str()))
        .collect();
    let unused = dictionary
        .names
        .keys()
        .filter(|name| !parameters.contains(name.as_str()));
    let unused: Vec<_> = unused.collect();
    assert!(unused.is_empty(), "{unused:?}");
}

#[test]
fn the_values_of_a_screen_are_suggested() {
    for library in libraries() {
        let writing = ScreenWriting::new(&library);
        let mut screens = library.screens.iter();
        let (id, screen) = screens
            .find(|(_, screen)| !screen.values.is_empty())
            .expect("values");
        let dictionary = writing.dictionary([screen]);
        let marked = "fn start(screen) { screen.values.";
        let words = words(marked);
        let family = ScriptFamily::default();
        let completer = Completer {
            script: marked,
            words: &words,
            family: &family,
            dictionary: &dictionary,
        };
        let spot = Spot::at(marked, &words, marked.len()).expect("a place to write");
        let suggestions = completer.suggestions(&spot);
        let is_value = |kind: &SuggestionKind| matches!(kind, SuggestionKind::Value(_));
        let values = suggestions.iter().filter(|suggestion| is_value(&suggestion.kind));
        let values: BTreeSet<_> = values.map(|suggestion| suggestion.text.as_str()).collect();
        let expected: BTreeSet<_> = screen.values.keys().map(String::as_str).collect();
        assert_eq!(values, expected, "{id}");
    }
}
