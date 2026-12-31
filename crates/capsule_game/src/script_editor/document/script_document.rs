use capsule_content::definition::DefinitionKind;
use capsule_content::definition::common::DefinitionId;
use capsule_content::layer::DefinitionKey;
use capsule_screen::player::{EditedScreen, EditedScripts};
use capsule_screen::writing::ScreenWriting;
use capsule_script::editing::{Selection, TextChange};
use capsule_script::fault::ScriptFault;
use egui::{Context, Id};

use super::{Caret, ScriptEditorError, ScriptFiles, ScriptReading, ScriptSource};

/// Seconds without any change after which the text is compiled.
const QUIET_TIME: f64 = 0.25;

/// A script that is open.
#[derive(Debug)]
pub struct ScriptDocument {
    /// What it is the script of.
    pub key: DefinitionKey,
    /// What the interface knows its text by.
    pub id: Id,
    /// Its text.
    pub text: String,
    /// The shared scripts its screen uses besides those it has without the player.
    pub added: Vec<DefinitionId>,
    /// What the files have.
    pub source: ScriptSource,
    /// What its text is made of.
    pub reading: ScriptReading,
    /// Why its text cannot be compiled, if it cannot.
    pub fault: Option<ScriptFault>,
    /// Where the player writes.
    pub selection: Selection,
    /// What is selected on the next picture, which shows it.
    pub jump: Option<Selection>,
    /// How many times the text has been changed.
    pub revision: u64,
    /// When the text was changed, until it is compiled.
    changed_at: Option<f64>,
}

impl ScriptDocument {
    /// Opens a script, `serial` telling apart the times it is.
    ///
    /// # Errors
    /// Fails when a file cannot be read or is not valid.
    pub fn open(key: DefinitionKey, files: &ScriptFiles, serial: u64) -> Result<Self, ScriptEditorError> {
        let source = files.read(&key)?;
        let text = source.text().to_owned();
        Ok(Self {
            id: Id::unique(("script", serial)),
            reading: ScriptReading::new(&text, &source),
            added: source.added.clone(),
            fault: None,
            selection: Selection::default(),
            jump: None,
            revision: 0,
            changed_at: Some(f64::NEG_INFINITY),
            key,
            text,
            source,
        })
    }

    /// Follows a change of the text at a moment, in seconds.
    pub fn follow(&mut self, now: f64) {
        self.reading = ScriptReading::new(&self.text, &self.source);
        self.revision += 1;
        self.changed_at = Some(now);
    }

    /// Compiles the text once the player has stopped writing.
    pub fn check(&mut self, writing: &ScreenWriting, now: f64) {
        if self
            .changed_at
            .take_if(|changed| now - *changed >= QUIET_TIME)
            .is_some()
        {
            self.fault = writing.fault(&self.text);
        }
    }

    /// Changes the text, which the player can undo.
    pub fn change(&mut self, change: &TextChange, context: &Context) {
        Caret::remember(context, self.id, &self.text, self.selection);
        change.apply(&mut self.text);
        self.follow(context.input(|input| input.time));
        self.select(change.selection, context);
    }

    /// Selects something, and goes there on the next picture.
    pub fn select(&mut self, selection: Selection, context: &Context) {
        Caret::select(context, self.id, &self.text, selection);
        self.selection = selection;
        self.jump = Some(selection);
    }

    /// Goes to a letter of a line, both being counted from 0.
    pub fn go_to(&mut self, line: usize, column: usize, context: &Context) {
        let position = self.reading.position(&self.text, line, column);
        self.select(Selection::at(position), context);
    }

    /// Reads the files again, which are those of another mod, what is not saved staying as it is.
    ///
    /// # Errors
    /// Fails when a file cannot be read or is not valid.
    pub fn read_again(&mut self, files: &ScriptFiles) -> Result<(), ScriptEditorError> {
        let source = files.read(&self.key)?;
        if self.is_saved() {
            source.text().clone_into(&mut self.text);
            self.added.clone_from(&source.added);
        }
        self.source = source;
        self.follow(f64::NEG_INFINITY);
        Ok(())
    }

    /// Whether the files have what is written.
    pub fn is_saved(&self) -> bool {
        self.text == self.source.text() && self.added == self.source.added
    }

    /// Whether it is as it was before the player.
    pub fn is_original(&self) -> bool {
        self.source.original.as_ref() == Some(&self.text) && self.added.is_empty()
    }

    /// The shared scripts its screen uses.
    pub fn uses(&self) -> impl Iterator<Item = &DefinitionId> {
        self.source.uses.iter().chain(&self.added)
    }

    /// Writes it into the mod.
    ///
    /// # Errors
    /// Fails when a file cannot be written.
    pub fn save(&mut self, files: &ScriptFiles) -> Result<(), ScriptEditorError> {
        files.write(&self.key, &self.source, &self.text, &self.added)?;
        self.source = files.read(&self.key)?;
        Ok(())
    }

    /// Puts it among the scripts that replace those of the content.
    pub fn put_in(&self, scripts: &mut EditedScripts) {
        let id = self.key.id.clone();
        match self.key.kind {
            DefinitionKind::Screen => {
                let screen = EditedScreen {
                    script: Some(self.text.clone()),
                    uses: Some(self.uses().cloned().collect()),
                };
                scripts.screens.insert(id, screen);
            }
            DefinitionKind::Script => {
                scripts.shared.insert(id, self.text.clone());
            }
            _ => {}
        }
    }
}
