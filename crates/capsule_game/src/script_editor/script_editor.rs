use std::collections::BTreeSet;

use anyhow::Error;
use capsule_content::definition::DefinitionKind;
use capsule_content::definition::common::DefinitionId;
use capsule_content::layer::DefinitionKey;
use capsule_content::library::ContentLibrary;
use capsule_script::editing::TextChange;
use egui::{CentralPanel, Context, Frame, Id, Key, LayerId, Margin, Modifiers, Panel, Ui, UiBuilder};
use tracing::{info, warn};

use super::catalogue::{ListRequest, ScriptCatalogue, ScriptList};
use super::code::{CodeArea, CodeColours, CodeOutcome, CodeView, DifferenceView};
use super::document::{ScriptDocument, ScriptEditorError, ScriptPlace};
use super::knowledge::{KnownScripts, ScriptKnowledge};
use super::panels::{
    BottomPage, BottomPanel, BottomRequest, BottomView, Departure, LineAnswer, LineDialog, NewScriptAnswer,
    NewScriptDialog, StatusLine, TabBar, TabRequest, ToolBar, ToolBarRequest,
};
use super::trial::{RunFailure, TrialLog, TrialRequest, TrialWindow};
use super::{EditorAction, OpenDialog, ScriptEditorView};
use crate::activity::GameSession;
use crate::panel_look::{PanelStyle, QuestionDialog, SaveNotice, UnsavedAnswer, UnsavedDialog};
use crate::report::causes;

const TOOL_BAR_HEIGHT: f32 = 40.0;
const LINE_HEIGHT: f32 = 26.0;
const LINE_MARGIN: Margin = Margin::symmetric(8, 2);
const LIST_WIDTH: f32 = 220.0;
const LIST_WIDTHS: [f32; 2] = [140.0, 420.0];
/// Largest share of the width that the list has.
const LARGEST_LIST: f32 = 0.5;
const PAGE_HEIGHT: f32 = 180.0;
const LEAST_PAGE: f32 = 80.0;
/// Largest share of the height that the part under the text has.
const LARGEST_PAGE: f32 = 0.7;
/// Whether a script goes away, by the texts of the answers.
const DELETION: [(bool, &str); 2] = [(false, "cancel"), (true, "delete")];

/// Opens the scripts of the screens, and tries them in the game.
#[derive(Debug)]
pub struct ScriptEditor {
    knowledge: ScriptKnowledge,
    /// The scripts that can be opened, until some of them change.
    catalogue: Option<ScriptCatalogue>,
    list: ScriptList,
    documents: Vec<ScriptDocument>,
    /// Position of the script that is shown.
    current: usize,
    /// How many scripts have been opened.
    opened: u64,
    code: CodeArea,
    bottom: BottomPanel,
    log: TrialLog,
    /// The screen the player has chosen to try the shared scripts.
    screen: Option<DefinitionId>,
    /// The screen the scripts are tried on, while they are.
    tried: Option<DefinitionId>,
    /// Whether the player goes back from what is tried to the scripts.
    ends_trial: bool,
    /// What became of the scripts the last time they were written.
    notice: Option<SaveNotice>,
    dialog: Option<OpenDialog>,
    /// Where the player goes on the next picture.
    asked: Option<ScriptPlace>,
    /// The mod whose scripts are open.
    receiver: Option<DefinitionId>,
    shows_difference: bool,
    /// Whether scripts have been written since the last call.
    is_written: bool,
}

impl ScriptEditor {
    /// Opens the editor without any script.
    pub fn new(library: &ContentLibrary) -> Self {
        Self {
            knowledge: ScriptKnowledge::new(library),
            catalogue: None,
            list: ScriptList::default(),
            documents: Vec::new(),
            current: 0,
            opened: 0,
            code: CodeArea::default(),
            bottom: BottomPanel::default(),
            log: TrialLog::default(),
            screen: None,
            tried: None,
            ends_trial: false,
            notice: None,
            dialog: None,
            asked: None,
            receiver: None,
            shows_difference: false,
            is_written: false,
        }
    }

    /// Opens a script on the next picture.
    pub fn open(&mut self, key: DefinitionKey) {
        self.asked = Some(ScriptPlace { key, letter: None });
    }

    /// Opens a script on one of its lines on the next picture, the first one being 0.
    pub fn open_at(&mut self, key: DefinitionKey, line: usize) {
        let letter = Some([line, 0]);
        self.asked = Some(ScriptPlace { key, letter });
    }

    /// Whether the files have everything that is written.
    pub fn is_saved(&self) -> bool {
        self.documents.iter().all(ScriptDocument::is_saved)
    }

    /// Writes every script into the mod, and tells whether they are written.
    pub fn save(&mut self, view: &mut ScriptEditorView) -> bool {
        self.write(view, |document| !document.is_saved())
    }

    /// Tells whether scripts have been written since the last call.
    pub const fn take_written(&mut self) -> bool {
        std::mem::replace(&mut self.is_written, false)
    }

    /// Leaves what is tried or what is over the scripts, and tells whether there was nothing to leave.
    pub fn leave(&mut self) -> bool {
        if self.tried.is_some() {
            self.ends_trial = true;
            return false;
        }
        self.dialog.take().is_none() && !self.code.leave()
    }

    /// Leaves what is tried, asks what becomes of what is not saved, and tells whether everything is.
    pub fn close(&mut self) -> bool {
        self.ends_trial = self.tried.is_some();
        self.depart(Departure::Outside).is_some()
    }

    /// Ends what is tried once the player has asked for it, or once it is over.
    pub fn settle(&mut self, session: &mut GameSession) {
        if self.tried.is_some() && (self.ends_trial || !session.is_trying()) {
            self.end_trial(session);
        }
    }

    /// Goes back to the scripts because those that are tried cannot go on, and shows where they fail.
    pub fn fail(&mut self, error: &Error, session: &mut GameSession) {
        warn!("the scripts that are tried fail: {error:?}");
        self.end_trial(session);
        let scripts = KnownScripts {
            library: session.library(),
            edited: session.edited(),
            documents: &self.documents,
        };
        let failure = RunFailure::of(error, &scripts, &mut self.knowledge);
        self.asked = failure.place().cloned();
        self.log.failure = Some(failure);
        self.bottom.page = Some(BottomPage::Problems);
    }

    /// Draws the editor, or what is over the game while the scripts are tried, and tells whether the player leaves it.
    pub fn show(&mut self, ui: &Ui, view: &mut ScriptEditorView) -> bool {
        self.log.follow(view.session);
        self.settle(view.session);
        PanelStyle::with(ui.ctx(), || match &self.tried {
            Some(screen) => {
                let screen = screen.clone();
                self.show_trial(ui.ctx(), screen, view);
                false
            }
            None => self.show_scripts(ui, view),
        })
    }

    fn end_trial(&mut self, session: &mut GameSession) {
        self.log.end(session);
        self.tried = None;
        self.ends_trial = false;
    }

    /// Draws what is over the game while the scripts are tried.
    fn show_trial(&mut self, context: &Context, tried: DefinitionId, view: &mut ScriptEditorView) {
        // The keys are for the game.
        context.memory_mut(|memory| memory.stop_text_input());
        let pressed = |modifiers, key| context.input_mut(|input| input.consume_key(modifiers, key));
        let ends = pressed(Modifiers::SHIFT, Key::F5);
        let restarts = pressed(Modifiers::NONE, Key::F5);
        let screen = view.session.screen();
        let window = TrialWindow {
            texts: view.texts,
            screen: screen
                .map(|screen| screen.id())
                .filter(|_| !view.session.is_loading()),
            memory: screen.map(|screen| screen.memory()),
            log: &self.log,
        };
        let request = window.show(context);
        if ends || request == Some(TrialRequest::End) {
            self.end_trial(view.session);
        } else if restarts || request == Some(TrialRequest::Restart) {
            self.try_on(tried, view.session);
        }
    }

    /// Draws the scripts and what is around them.
    fn show_scripts(&mut self, ui: &Ui, view: &mut ScriptEditorView) -> bool {
        let context = ui.ctx();
        self.follow_receiver(view);
        if let Some(place) = self.asked.take() {
            self.go(place, view, context);
        }
        let now = context.input(|input| input.time);
        for document in &mut self.documents {
            document.check(&self.knowledge.writing, now);
        }
        let builder = UiBuilder::new()
            .max_rect(ui.available_rect_before_wrap())
            .layer_id(LayerId::background());
        let mut ui = Ui::new(context.clone(), Id::unique("script editor"), builder);
        ui.visuals_mut().error_fg_color = CodeColours::FAULT;
        ui.painter()
            .rect_filled(ui.max_rect(), 0.0, ui.visuals().panel_fill);
        // What is under a question does not have the keys.
        let is_covered = self.dialog.is_some();
        let events = is_covered.then(|| ui.input_mut(|input| std::mem::take(&mut input.events)));
        let mut actions = self.take_keys(&ui);
        actions.extend(self.show_panels(&mut ui, view));
        if let Some(events) = events {
            ui.input_mut(|input| input.events = events);
        }
        let mut departure = self.show_dialog(&ui, view);
        for action in actions {
            departure = self.obey(action, view, context).or(departure);
        }
        if let Some(Departure::Script(key)) = &departure {
            self.close_script(key);
        }
        departure == Some(Departure::Outside)
    }

    /// Follows the keys that are the same everywhere in the editor.
    fn take_keys(&mut self, ui: &Ui) -> Vec<EditorAction> {
        let keys = [
            (Modifiers::NONE, Key::F5, EditorAction::Bar(ToolBarRequest::Try)),
            // It comes before the one without shift, which would also take it.
            (
                Modifiers::COMMAND | Modifiers::SHIFT,
                Key::S,
                EditorAction::SaveAll,
            ),
            (
                Modifiers::COMMAND,
                Key::S,
                EditorAction::Bar(ToolBarRequest::Save),
            ),
            (
                Modifiers::COMMAND,
                Key::W,
                EditorAction::Tab(TabRequest::Close(self.current)),
            ),
        ];
        let pressed = |modifiers, key| ui.input_mut(|input| input.consume_key(modifiers, key));
        if pressed(Modifiers::COMMAND, Key::P) {
            self.list.look();
        }
        let keys = keys
            .into_iter()
            .filter(|(modifiers, key, _)| pressed(*modifiers, *key));
        keys.map(|(_, _, action)| action).collect()
    }

    /// Draws the panels, and gives what the player asks.
    fn show_panels(&mut self, ui: &mut Ui, view: &ScriptEditorView) -> Vec<EditorAction> {
        let texts = view.texts;
        let mut actions = Vec::new();
        let files = view.files();
        let catalogue = self
            .catalogue
            .get_or_insert_with(|| ScriptCatalogue::read(&files));
        let scripts = KnownScripts {
            library: view.session.library(),
            edited: view.session.edited(),
            documents: &self.documents,
        };
        let shown = self.documents.get(self.current);
        let screens: Vec<_> = shown
            .iter()
            .flat_map(|shown| scripts.screens(&shown.key))
            .collect();
        let screens: Vec<_> = screens.into_iter().map(|(id, _)| id).collect();
        // What is written after a save is not saved.
        let is_stale = |notice: &&SaveNotice| {
            **notice == SaveNotice::Saved && shown.is_some_and(|shown| !shown.is_saved())
        };
        let notice = self.notice.as_ref().filter(|notice| !is_stale(notice));
        let bar = Panel::top("script tools")
            .exact_size(TOOL_BAR_HEIGHT)
            .resizable(false)
            .frame(PanelStyle::frame())
            .show(ui, |ui| {
                let bar = ToolBar {
                    texts,
                    document: shown,
                    screens: &screens,
                    screen: tried_screen(&screens, self.screen.as_ref(), view.session),
                    shows_difference: self.shows_difference,
                    notice,
                };
                bar.show(ui)
            });
        actions.extend(bar.inner.map(EditorAction::Bar));
        let side = ui.available_width() * LARGEST_LIST;
        let [narrowest, widest] = LIST_WIDTHS.map(|width| width.min(side));
        let list = Panel::left("script list")
            .default_size(LIST_WIDTH.min(widest))
            .size_range(narrowest..=widest)
            .frame(PanelStyle::frame())
            .show(ui, |ui| self.list.show(ui, texts, catalogue, &scripts, shown));
        actions.extend(list.inner.map(EditorAction::List));
        let Some(key) = shown.map(|shown| shown.key.clone()) else {
            let empty = CentralPanel::default().frame(PanelStyle::frame());
            empty.show(ui, |ui| ui.weak(texts.interface("choose_script")));
            return actions;
        };
        let family = self.knowledge.family(&scripts, &key);
        let dictionary = self.knowledge.dictionary(&scripts, &key);
        let code = CodeView {
            texts,
            family: &family,
            dictionary: &dictionary,
        };
        let line = PanelStyle::frame().inner_margin(LINE_MARGIN);
        if let Some(document) = self.documents.get(self.current) {
            let status = Panel::bottom("script status").exact_size(LINE_HEIGHT);
            let status = status.resizable(false).frame(line).show(ui, |ui| {
                let status = StatusLine {
                    texts,
                    document,
                    call: self.code.call(document, code),
                };
                status.show(ui)
            });
            let asks_line = status.inner.then_some(EditorAction::Code(CodeOutcome::AskLine));
            actions.extend(asks_line);
        }
        let bottom_view = BottomView {
            texts,
            documents: &self.documents,
            log: &self.log,
            code,
        };
        let bottom = &mut self.bottom;
        let page = if bottom.page.is_some() {
            let largest = ui.available_height() * LARGEST_PAGE;
            let page = Panel::bottom("script page").default_size(PAGE_HEIGHT.min(largest));
            page.size_range(LEAST_PAGE.min(largest)..=largest).resizable(true)
        } else {
            Panel::bottom("script titles")
                .exact_size(LINE_HEIGHT)
                .resizable(false)
        };
        let asked = page.frame(line).show(ui, |ui| {
            let asked = bottom.show_titles(ui, &bottom_view);
            asked.or(bottom.show_page(ui, &bottom_view))
        });
        actions.extend(asked.inner.map(EditorAction::Bottom));
        let central = CentralPanel::default().frame(Frame::new());
        central.show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let tabs = TabBar {
                texts,
                documents: &self.documents,
                current: self.current,
            };
            let tabs = PanelStyle::frame()
                .inner_margin(LINE_MARGIN)
                .show(ui, |ui| tabs.show(ui));
            actions.extend(tabs.inner.map(EditorAction::Tab));
            let Some(document) = self.documents.get_mut(self.current) else {
                return;
            };
            if self.shows_difference {
                let difference = DifferenceView {
                    texts,
                    original: document.source.original.as_deref().unwrap_or_default(),
                    script: &document.text,
                };
                let line = difference.show(ui, self.code.size());
                actions.extend(line.map(|line| {
                    EditorAction::Go(ScriptPlace {
                        key: key.clone(),
                        letter: Some([line, 0]),
                    })
                }));
            } else {
                actions.extend(self.code.show(ui, document, code).map(EditorAction::Code));
            }
        });
        actions
    }

    /// Draws the question the player is asked, and gives where they go once they have answered.
    fn show_dialog(&mut self, ui: &Ui, view: &mut ScriptEditorView) -> Option<Departure> {
        let texts = view.texts;
        match self.dialog.as_mut()? {
            OpenDialog::Line(dialog) => {
                let answer = dialog.show(ui, texts)?;
                self.dialog = None;
                if let LineAnswer::Go(line) = answer
                    && let Some(document) = self.documents.get_mut(self.current)
                {
                    document.go_to(line, 0, ui.ctx());
                }
                None
            }
            OpenDialog::New(dialog) => {
                let shown = self.documents.get(self.current).map(|document| &document.key);
                let user = shown.filter(|key| key.kind != DefinitionKind::Script);
                let user = user.map(|key| &key.id);
                let answer = dialog.show(ui, texts, self.catalogue.as_ref()?, user)?;
                self.dialog = None;
                if let NewScriptAnswer::Make { id, is_used } = answer {
                    self.make(id, is_used, view, ui.ctx());
                }
                None
            }
            OpenDialog::Delete(key) => {
                let key = key.clone();
                let question = QuestionDialog {
                    texts,
                    title: "delete",
                    name: key.id.as_str(),
                    answers: &DELETION,
                    otherwise: false,
                };
                let is_deleted = question.show(ui)?;
                self.dialog = None;
                if is_deleted {
                    self.delete(&key, view);
                }
                None
            }
            OpenDialog::Unsaved(departure) => {
                let departure = departure.clone();
                let names = self.unsaved(&departure).map(|document| document.key.id.as_str());
                let name = names.collect::<Vec<_>>().join(", ");
                let answer = UnsavedDialog { texts, name: &name }.show(ui)?;
                self.dialog = None;
                let goes = match answer {
                    UnsavedAnswer::Save => self.write(view, |document| is_left(document, &departure)),
                    UnsavedAnswer::Discard => true,
                    UnsavedAnswer::Stay => false,
                };
                goes.then_some(departure)
            }
        }
    }

    /// Does what the player asks, and gives where they go.
    fn obey(
        &mut self,
        action: EditorAction,
        view: &mut ScriptEditorView,
        context: &Context,
    ) -> Option<Departure> {
        match action {
            EditorAction::Bar(request) => return self.obey_bar(request, view, context),
            EditorAction::List(ListRequest::Open(key)) => {
                self.go(ScriptPlace { key, letter: None }, view, context)
            }
            EditorAction::List(ListRequest::New) => {
                self.dialog = Some(OpenDialog::New(NewScriptDialog::default()))
            }
            EditorAction::List(ListRequest::Use(script)) => {
                if let Some(document) = self.documents.get_mut(self.current) {
                    document.added.push(script);
                }
            }
            EditorAction::List(ListRequest::Leave(script)) => {
                if let Some(document) = self.documents.get_mut(self.current) {
                    document.added.retain(|added| *added != script);
                }
            }
            EditorAction::Tab(TabRequest::Show(position)) => {
                self.current = position;
                self.shows_difference = false;
            }
            EditorAction::Tab(TabRequest::Close(position)) => {
                let key = self.documents.get(position)?.key.clone();
                return self.depart(Departure::Script(key));
            }
            EditorAction::Code(CodeOutcome::Definition { script, line }) => {
                let place = ScriptPlace {
                    key: DefinitionKey {
                        kind: DefinitionKind::Script,
                        id: script,
                    },
                    letter: Some([line, 0]),
                };
                self.go(place, view, context);
            }
            EditorAction::Code(CodeOutcome::AskLine) => {
                self.dialog = Some(OpenDialog::Line(LineDialog::default()))
            }
            EditorAction::SaveAll if self.is_saved() => {}
            EditorAction::SaveAll => {
                self.save(view);
            }
            EditorAction::Bottom(BottomRequest::Clear) => self.log.lines.clear(),
            EditorAction::Bottom(BottomRequest::Go(place)) | EditorAction::Go(place) => {
                self.go(place, view, context)
            }
        }
        None
    }

    fn obey_bar(
        &mut self,
        request: ToolBarRequest,
        view: &mut ScriptEditorView,
        context: &Context,
    ) -> Option<Departure> {
        let shown = self
            .documents
            .get(self.current)
            .map(|document| document.key.clone());
        match request {
            ToolBarRequest::Choose(screen) => self.screen = Some(screen),
            ToolBarRequest::Compare => self.shows_difference = !self.shows_difference,
            ToolBarRequest::Try => {
                let scripts = KnownScripts {
                    library: view.session.library(),
                    edited: view.session.edited(),
                    documents: &self.documents,
                };
                let screens: Vec<_> = scripts.screens(&shown?).map(|(id, _)| id).collect();
                let screen = tried_screen(&screens, self.screen.as_ref(), view.session)?.clone();
                self.start(screen, view.session, context);
            }
            ToolBarRequest::Save => {
                // A screen cannot open without the scripts it uses.
                let shown = self.documents.get(self.current)?;
                let added = shown.added.iter().map(|id| DefinitionKey {
                    kind: DefinitionKind::Script,
                    id: id.clone(),
                });
                let written: Vec<_> = added.chain([shown.key.clone()]).collect();
                self.write(view, |document| written.contains(&document.key));
            }
            ToolBarRequest::Restore => {
                let document = self.documents.get_mut(self.current)?;
                let original = document.source.original.clone()?;
                if document.text != original {
                    let change = TextChange {
                        selection: document.selection,
                        ..TextChange::write(0..document.text.len(), original)
                    };
                    document.change(&change, context);
                }
                document.added.clear();
                self.shows_difference = false;
                self.write(view, |document| Some(&document.key) == shown.as_ref());
            }
            ToolBarRequest::Delete => self.dialog = Some(OpenDialog::Delete(shown?)),
        }
        None
    }

    /// Reads the scripts again when another mod receives them.
    fn follow_receiver(&mut self, view: &ScriptEditorView) {
        if self.receiver.as_ref() == Some(view.receiver.id()) {
            return;
        }
        self.receiver = Some(view.receiver.id().clone());
        self.catalogue = None;
        let files = view.files();
        for document in &mut self.documents {
            if let Err(error) = document.read_again(&files) {
                self.notice = Some(refused(&error));
            }
        }
    }

    /// Shows a place, whose script is opened if it is not.
    fn go(&mut self, place: ScriptPlace, view: &ScriptEditorView, context: &Context) {
        let ScriptPlace { key, letter } = place;
        let known = self.documents.iter().position(|document| document.key == key);
        let position = match known {
            Some(position) => position,
            None => match ScriptDocument::open(key, &view.files(), self.opened) {
                Ok(document) => {
                    self.opened += 1;
                    self.documents.push(document);
                    self.documents.len() - 1
                }
                Err(error) => {
                    self.notice = Some(refused(&error));
                    return;
                }
            },
        };
        self.current = position;
        self.shows_difference = false;
        let document = &mut self.documents[position];
        match letter {
            Some([line, column]) => document.go_to(line, column, context),
            None => document.select(document.selection, context),
        }
    }

    /// Makes a shared script, which the script that is shown uses if the player wants.
    fn make(&mut self, id: DefinitionId, is_used: bool, view: &ScriptEditorView, context: &Context) {
        if is_used && let Some(user) = self.documents.get_mut(self.current) {
            user.added.push(id.clone());
        }
        let text = format!("fn {id}() {{\n    \n}}\n");
        let key = DefinitionKey {
            kind: DefinitionKind::Script,
            id,
        };
        self.go(ScriptPlace { key, letter: None }, view, context);
        if let Some(document) = self.documents.get_mut(self.current) {
            document.change(&TextChange::write(0..0, text), context);
            document.go_to(1, usize::MAX, context);
        }
    }

    /// Removes a script that only the mod has, unless a screen or a mind uses it.
    fn delete(&mut self, key: &DefinitionKey, view: &mut ScriptEditorView) {
        // What is saved uses it as long as what is written is not saved too.
        let users: BTreeSet<_> = [self.documents.as_slice(), &[]]
            .into_iter()
            .flat_map(|documents| {
                let scripts = KnownScripts {
                    library: view.session.library(),
                    edited: view.session.edited(),
                    documents,
                };
                scripts.users(key).map(|user| user.id.to_string())
            })
            .collect();
        if !users.is_empty() {
            let title = view.texts.interface("used_by");
            let users = Vec::from_iter(users).join(", ");
            self.notice = Some(SaveNotice::Failed(format!("{title} {users}")));
            return;
        }
        if let Err(error) = view.files().remove(key) {
            self.notice = Some(refused(&error));
            return;
        }
        let mut edited = view.session.edited().clone();
        edited.shared.remove(&key.id);
        view.session.edit(edited);
        self.close_script(key);
        self.catalogue = None;
        self.notice = None;
    }

    /// Writes some scripts into the mod, and tells whether they are written.
    fn write(&mut self, view: &mut ScriptEditorView, is_wanted: impl Fn(&ScriptDocument) -> bool) -> bool {
        let mut edited = view.session.edited().clone();
        let mut failure = None;
        for document in self.documents.iter_mut().filter(|document| is_wanted(document)) {
            if let Err(error) = document.save(&view.files()) {
                failure = Some(refused(&error));
                break;
            }
            info!(script = %document.key.id, "script saved");
            self.is_written = true;
            document.put_in(&mut edited);
        }
        view.session.edit(edited);
        self.catalogue = None;
        let is_written = failure.is_none();
        self.notice = Some(failure.unwrap_or(SaveNotice::Saved));
        is_written
    }

    /// Tries the scripts on a screen, unless one of them cannot be compiled, which is shown.
    fn start(&mut self, screen: DefinitionId, session: &mut GameSession, context: &Context) {
        for document in &mut self.documents {
            document.check(&self.knowledge.writing, f64::INFINITY);
        }
        let scripts = KnownScripts {
            library: session.library(),
            edited: session.edited(),
            documents: &self.documents,
        };
        let key = DefinitionKey {
            kind: DefinitionKind::Screen,
            id: screen.clone(),
        };
        let shared = scripts.shared(&key);
        let is_part = |document: &ScriptDocument| {
            document.key == key
                || (document.key.kind == DefinitionKind::Script && shared.contains(&document.key.id))
        };
        let mut documents = self.documents.iter();
        let wrong = documents.position(|document| document.fault.is_some() && is_part(document));
        if let Some(position) = wrong {
            self.current = position;
            self.bottom.page = Some(BottomPage::Problems);
            let document = &mut self.documents[position];
            let place = document.fault.as_ref().and_then(|fault| fault.place());
            if let Some((line, column)) = place.map(|step| (step.line, step.column)) {
                document.go_to(line, column, context);
            }
            return;
        }
        self.log = TrialLog::default();
        self.try_on(screen, session);
    }

    /// Starts a screen with the scripts that are open.
    fn try_on(&mut self, screen: DefinitionId, session: &mut GameSession) {
        let mut scripts = session.edited().clone();
        for document in self.documents.iter().filter(|document| document.fault.is_none()) {
            document.put_in(&mut scripts);
        }
        self.tried = Some(screen.clone());
        if let Err(error) = session.try_scripts(scripts, screen) {
            self.fail(&error.into(), session);
        }
    }

    /// Goes somewhere, once the player has said what becomes of what is not saved.
    fn depart(&mut self, departure: Departure) -> Option<Departure> {
        if self.unsaved(&departure).next().is_none() {
            return Some(departure);
        }
        self.dialog = Some(OpenDialog::Unsaved(departure));
        None
    }

    /// The scripts that would be lost.
    fn unsaved(&self, departure: &Departure) -> impl Iterator<Item = &ScriptDocument> {
        self.documents
            .iter()
            .filter(move |document| is_left(document, departure))
    }

    /// Closes a script, the one after it being shown.
    fn close_script(&mut self, key: &DefinitionKey) {
        let Some(position) = self.documents.iter().position(|document| document.key == *key) else {
            return;
        };
        self.documents.remove(position);
        if position < self.current || self.current == self.documents.len() {
            self.current = self.current.saturating_sub(1);
        }
        self.shows_difference = false;
    }
}

/// Whether a script is not saved and would be lost.
fn is_left(document: &ScriptDocument, departure: &Departure) -> bool {
    let is_concerned = match departure {
        Departure::Script(key) => document.key == *key,
        Departure::Outside => true,
    };
    is_concerned && !document.is_saved()
}

/// The screen on which a script is tried: the one the player has chosen, the one that is shown, or the first one.
fn tried_screen<'a>(
    screens: &[&'a DefinitionId],
    chosen: Option<&DefinitionId>,
    session: &GameSession,
) -> Option<&'a DefinitionId> {
    let shown = session.screen().map(|screen| screen.id());
    let known = [chosen, shown].into_iter().flatten();
    let mut known = known.filter_map(|wanted| screens.iter().find(|screen| **screen == wanted));
    known.next().or(screens.first()).copied()
}

/// What the player reads when a file cannot be used.
fn refused(error: &ScriptEditorError) -> SaveNotice {
    warn!("the script cannot be used: {error:?}");
    SaveNotice::Failed(causes(error))
}
