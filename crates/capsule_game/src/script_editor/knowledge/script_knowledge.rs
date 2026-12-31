use std::collections::BTreeMap;
use std::sync::Arc;

use capsule_content::definition::DefinitionKind;
use capsule_content::definition::common::DefinitionId;
use capsule_content::layer::DefinitionKey;
use capsule_content::library::ContentLibrary;
use capsule_screen::writing::ScreenWriting;
use capsule_script::completion::Dictionary;
use capsule_script::help::FunctionOrigin;
use capsule_script::link::ScriptFamily;
use capsule_script::source::ScriptOutline;

use super::KnownScripts;

/// A text that has been read.
#[derive(Debug, Clone)]
struct ReadScript {
    text: String,
    outline: Arc<ScriptOutline>,
}

/// What some screens give to a script.
#[derive(Debug, Clone)]
struct ScreensDictionary {
    screens: Vec<DefinitionId>,
    is_of_minds: bool,
    dictionary: Arc<Dictionary>,
}

/// What each script can use, made again when what it comes from changes.
#[derive(Debug)]
pub struct ScriptKnowledge {
    /// What compiles the scripts, and tells what the game gives them.
    pub writing: ScreenWriting,
    outlines: BTreeMap<DefinitionKey, ReadScript>,
    dictionary: Option<ScreensDictionary>,
}

impl ScriptKnowledge {
    /// Reads what the game gives to every script.
    pub fn new(library: &ContentLibrary) -> Self {
        Self {
            writing: ScreenWriting::new(library),
            outlines: BTreeMap::new(),
            dictionary: None,
        }
    }

    /// A script and those it goes with.
    pub fn family(&mut self, scripts: &KnownScripts, key: &DefinitionKey) -> ScriptFamily {
        let shared = scripts.shared(key).into_iter().map(|id| {
            let key = DefinitionKey {
                kind: DefinitionKind::Script,
                id: id.clone(),
            };
            (id, self.outline(scripts, &key))
        });
        ScriptFamily {
            shared: shared.collect(),
            own: self.outline(scripts, key),
        }
    }

    /// What the game gives to a script.
    pub fn dictionary(&mut self, scripts: &KnownScripts, key: &DefinitionKey) -> Arc<Dictionary> {
        let screens: Vec<_> = scripts.screens(key).collect();
        let is_same = |known: &&ScreensDictionary| {
            known.screens.iter().eq(screens.iter().map(|(id, _)| *id))
                && known.is_of_minds == scripts.is_of_minds(key)
        };
        if let Some(known) = self.dictionary.as_ref().filter(is_same) {
            return Arc::clone(&known.dictionary);
        }
        let is_of_minds = scripts.is_of_minds(key);
        let mut dictionary = self.writing.dictionary(screens.iter().map(|(_, screen)| *screen));
        if is_of_minds {
            // What the screens have is not there.
            dictionary = Dictionary {
                functions: dictionary.functions,
                ..Dictionary::default()
            };
            dictionary
                .functions
                .retain(|help| help.origin == FunctionOrigin::Language);
        }
        let dictionary = Arc::new(dictionary);
        self.dictionary = Some(ScreensDictionary {
            screens: screens.into_iter().map(|(id, _)| id.clone()).collect(),
            is_of_minds,
            dictionary: Arc::clone(&dictionary),
        });
        dictionary
    }

    fn outline(&mut self, scripts: &KnownScripts, key: &DefinitionKey) -> Arc<ScriptOutline> {
        if let Some(document) = scripts.document(key) {
            return Arc::clone(&document.reading.outline);
        }
        let text = scripts.text(key).unwrap_or_default();
        let known = self.outlines.get(key).filter(|known| known.text == text);
        if let Some(known) = known {
            return Arc::clone(&known.outline);
        }
        let outline = Arc::new(ScriptOutline::new(text));
        let read = ReadScript {
            text: text.to_owned(),
            outline: Arc::clone(&outline),
        };
        self.outlines.insert(key.clone(), read);
        outline
    }
}
