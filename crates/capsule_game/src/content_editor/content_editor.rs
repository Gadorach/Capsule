use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use capsule_authoring::bench::BenchChange;
use capsule_content::definition::DefinitionKind;
use capsule_content::definition::common::DefinitionId;
use capsule_content::definition::form::{FormDefinition, FormPreview, FormTrial};
use capsule_content::layer::DefinitionKey;
use capsule_content::library::ContentLibrary;
use capsule_render::renderer::DrawTarget;
use egui::{
    CentralPanel, Context, Id, Key, KeyboardShortcut, LayerId, Modifiers, Panel, Rect, RichText, ScrollArea,
    Ui, UiBuilder,
};
use tracing::{info, warn};
use wgpu::CommandEncoder;

use super::choices::{ChoiceShelf, ValueNames};
use super::fields::{FormAnswer, FormView};
use super::opened::{DraftCheck, OpenedContent, OpeningError};
use super::panels::{DefinitionList, ListRequest, NewAnswer, NewDialog, TopBar, TopBarRequest};
use super::preview::{HeardItem, HeardPreview, PreviewPanel, PreviewRequest, PreviewSubject};
use super::{ContentEditorView, ContentQuestion, ContentRequest};
use crate::activity::ContentTrial;
use crate::background::Pending;
use crate::drawing::{PictureOptions, PicturePainter};
use crate::editor::EditedMod;
use crate::panel_look::{PanelStyle, UnsavedAnswer, UnsavedDialog};
use crate::report::causes;

/// Name of the thread that reads the definitions.
const READER: &str = "definitions";
const LIST_WIDTH: f32 = 260.0;
const LIST_WIDTHS: [f32; 2] = [160.0, 420.0];
/// Largest share of the width of the window that the list has.
const LARGEST_LIST: f32 = 0.35;
const TITLE_SIZE: f32 = 18.0;
const UNDO: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Z);
const REDO: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Y);
const SAVE: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::S);

/// Changes what the game knows, and writes it into a mod of the player.
#[derive(Debug)]
pub struct ContentEditor {
    /// The definitions, while they are being read.
    reading: Option<Pending<Result<OpenedContent, OpeningError>>>,
    opened: Option<OpenedContent>,
    list: DefinitionList,
    choices: ChoiceShelf,
    check: DraftCheck,
    /// The definition that is shown, and the position of its page.
    shown: Option<DefinitionKey>,
    page: usize,
    /// What asks for a new definition, while it is open.
    dialog: Option<NewDialog>,
    /// Whether the player leaves while something has not been written.
    is_leaving: bool,
    /// Whether the files of the mod have changed since it was last asked.
    has_written: bool,
    /// What the game shows of the definition.
    preview: PreviewPanel,
    /// What the player listens to.
    heard: HeardPreview,
    /// Why the last thing could not be done.
    failure: Option<String>,
}

impl ContentEditor {
    /// Opens the editor on a mod of the player.
    pub fn new(receiver: &EditedMod, library: &ContentLibrary) -> Self {
        let mut editor = Self {
            reading: None,
            opened: None,
            list: DefinitionList::of(DefinitionKind::Mission),
            choices: ChoiceShelf::default(),
            check: DraftCheck::default(),
            shown: None,
            page: 0,
            dialog: None,
            is_leaving: false,
            has_written: false,
            preview: PreviewPanel::default(),
            heard: HeardPreview::default(),
            failure: None,
        };
        editor.read(receiver, library);
        editor
    }

    /// Starts to read the definitions of a mod, which have what other editors have written, unless some are not written.
    pub fn read(&mut self, receiver: &EditedMod, library: &ContentLibrary) {
        if !self.is_saved() {
            return;
        }
        let (paths, modification) = (library.paths.clone(), receiver.clone());
        match Pending::start(READER, move || OpenedContent::read(&paths, modification)) {
            Ok(reading) => self.reading = Some(reading),
            Err(error) => warn!("the definitions are not read: {error}"),
        }
    }

    /// Shows the models as they are now, and the colours that they give to choices, another editor having changed some.
    pub fn follow_models(&mut self) {
        self.choices.forget_models();
        self.preview.follow_models();
    }

    /// Whether the definitions are being read or checked.
    pub const fn is_busy(&self) -> bool {
        self.reading.is_some() || self.check.is_busy() || self.preview.is_busy() || self.heard.is_busy()
    }

    /// Makes what the game shows of the definition go on until a moment.
    pub fn advance(&mut self, now: Instant) {
        self.preview.advance(now);
        self.heard.advance(now);
    }

    /// Stops what is heard, while something else is shown.
    pub fn rest(&mut self) {
        self.preview.rest();
        self.heard.stop();
    }

    /// Where what the game shows is and how it is made, `resolution` being the one of the game in hundredths.
    pub fn picture(&self, resolution: u32) -> Option<PictureOptions> {
        self.preview.picture(resolution)
    }

    /// Draws what the game shows of the definition, if there is something.
    pub fn draw(
        &self,
        painter: &mut PicturePainter,
        encoder: &mut CommandEncoder,
        target: DrawTarget,
    ) -> bool {
        self.preview.draw(painter, encoder, target)
    }

    fn receive(&mut self, read: Result<OpenedContent, OpeningError>) {
        match read {
            Ok(opened) => {
                self.opened = Some(opened);
                self.check.start_again();
                self.choices = ChoiceShelf::default();
            }
            Err(error) => self.fail(&error),
        }
    }

    fn fail(&mut self, error: &OpeningError) {
        warn!("the editor cannot go on: {error:?}");
        self.failure = Some(causes(error));
    }

    /// Shows a definition.
    pub fn open(&mut self, key: DefinitionKey) {
        if self.list.kind != key.kind || self.shown.is_none() {
            self.page = 0;
        }
        self.list.kind = key.kind;
        if self.shown.as_ref() != Some(&key) {
            self.preview.look_at_everything();
            self.heard.stop();
        }
        self.shown = Some(key);
    }

    /// Shows another page of the definition.
    pub const fn turn_to(&mut self, page: usize) {
        self.page = page;
    }

    /// Whether the files of the mod have everything.
    pub fn is_saved(&self) -> bool {
        self.opened.as_ref().is_none_or(|opened| opened.bench.is_saved())
    }

    /// The mod that receives the definitions, once they are read.
    pub fn modification(&self) -> Option<&DefinitionId> {
        self.opened.as_ref().map(|opened| opened.modification.id())
    }

    /// Tells whether the files of the mod have changed since the last call.
    pub const fn take_written(&mut self) -> bool {
        std::mem::replace(&mut self.has_written, false)
    }

    /// Leaves what is over the definitions, and tells whether there was nothing to leave.
    pub fn leave(&mut self) -> bool {
        self.dialog.take().is_none() && !std::mem::take(&mut self.is_leaving)
    }

    /// Asks what becomes of the changes that are not written before the editor is left, and tells whether there are none.
    pub fn close(&mut self) -> bool {
        self.is_leaving = !self.is_saved();
        !self.is_leaving
    }

    /// Writes what has changed if the game can use it, and tells whether it is written.
    pub fn save(&mut self, library: &ContentLibrary) -> bool {
        let Some(opened) = self.opened.as_mut().filter(|opened| !opened.bench.is_saved()) else {
            return true;
        };
        let checked = self
            .check
            .settle(&opened.bench, &opened.modification, &library.paths);
        if checked.is_none() {
            return false;
        }
        match opened.save() {
            Ok(()) => {
                info!(modification = %opened.modification.id(), "definitions saved");
                self.failure = None;
                self.has_written = true;
                true
            }
            Err(error) => {
                self.fail(&error);
                false
            }
        }
    }

    /// Puts a file of the player in the mod, and names it where it was asked.
    pub fn answer(&mut self, question: &ContentQuestion, path: &Path) {
        let Some(opened) = &mut self.opened else {
            return;
        };
        match opened.bring(question, path) {
            Ok(()) => self.failure = None,
            Err(error) => self.fail(&error),
        }
    }

    /// Draws the editor, and follows what the player does.
    pub fn show(&mut self, ui: &Ui, view: &ContentEditorView) -> Option<ContentRequest> {
        let area = ui.available_rect_before_wrap();
        PanelStyle::with(ui.ctx(), || self.show_panels(ui.ctx(), area, view))
    }

    fn show_panels(
        &mut self,
        context: &Context,
        area: Rect,
        view: &ContentEditorView,
    ) -> Option<ContentRequest> {
        let builder = UiBuilder::new().max_rect(area).layer_id(LayerId::background());
        let mut ui = Ui::new(context.clone(), Id::unique("content editor"), builder);
        if self.reading.is_some() && self.opened.is_some() {
            // What is read replaces everything.
            ui.disable();
        }
        if let Some(read) = self.reading.as_ref().and_then(Pending::poll) {
            self.reading = None;
            if let Ok(read) = read {
                self.receive(read);
            }
        }
        let moment = ui.input(|input| input.time);
        if let Some(opened) = &self.opened {
            self.check
                .follow(&opened.bench, &opened.modification, &view.library.paths, moment);
            self.choices.follow(&opened.bench);
        }
        let request = self.show_bar(&mut ui, view);
        let mut answer = FormAnswer::default();
        if self.opened.is_some() {
            let [narrowest, widest] = LIST_WIDTHS.map(|width| width.min(ui.available_width() * LARGEST_LIST));
            let list = Panel::left("definitions")
                .default_size(LIST_WIDTH.min(widest))
                .size_range(narrowest..=widest)
                .frame(PanelStyle::frame());
            let asked = list.show(&mut ui, |ui| self.show_list(ui, view)).inner;
            let previewed = self.previewed(view).zip(self.shown.as_ref());
            let request = previewed.map(|(form, key)| {
                let library = self.check.library();
                // A new definition is not there until it has been put together with the others.
                let library = library.filter(|library| library.tables.definitions().contains_key(key));
                PreviewRequest {
                    form,
                    library,
                    id: &key.id,
                }
            });
            self.preview.show(&mut ui, view, request);
            CentralPanel::default()
                .frame(PanelStyle::frame())
                .show(&mut ui, |ui| {
                    self.show_definition(ui, view, &mut answer);
                });
            self.obey(asked, view);
            answer.changes.extend(self.show_dialog(&ui, view));
        } else {
            CentralPanel::default()
                .frame(PanelStyle::frame())
                .show(&mut ui, |ui| {
                    ui.centered_and_justified(|ui| match &self.failure {
                        Some(failure) => ui.colored_label(ui.visuals().error_fg_color, failure),
                        None => ui.spinner(),
                    });
                });
        }
        if ui.is_enabled() {
            self.take_shortcuts(&ui, view);
        }
        if let Some((form, key)) = self.previewed(view).zip(self.shown.as_ref()) {
            self.preview.follow(&answer, key, &form.parts);
        }
        if let Some(item) = answer.heard.take() {
            self.heard.toggle(item);
        }
        self.heard.follow(view, self.check.library());
        self.apply(&answer.changes);
        let is_held = ui.input(|input| input.pointer.any_down()) || context.text_edit_focused();
        if let Some(opened) = self.opened.as_mut().filter(|_| !is_held) {
            opened.bench.settle();
        }
        if self.reading.is_some() || self.check.is_busy() {
            context.request_repaint();
        }
        if self.ask(&ui, view) {
            return Some(ContentRequest::Close);
        }
        request
            .or_else(|| answer.asked.map(ContentRequest::Ask))
            .or_else(|| answer.model.map(ContentRequest::Show))
    }

    /// Does what the fields ask.
    fn apply(&mut self, changes: &[BenchChange]) {
        let Some(opened) = self.opened.as_mut().filter(|_| !changes.is_empty()) else {
            return;
        };
        if let Err(error) = opened.bench.apply(changes) {
            self.fail(&error.into());
        } else {
            self.failure = None;
        }
    }

    fn show_bar(&mut self, ui: &mut Ui, view: &ContentEditorView) -> Option<ContentRequest> {
        let bar = Panel::top("content bar")
            .exact_size(TopBar::HEIGHT)
            .resizable(false)
            .frame(PanelStyle::frame());
        let asked = bar.show(ui, |ui| {
            let opened = self.opened.as_ref();
            let bench = opened.map(|opened| &opened.bench);
            let bar = TopBar {
                texts: view.texts,
                can_undo: bench.is_some_and(|bench| bench.can_undo()),
                can_redo: bench.is_some_and(|bench| bench.can_redo()),
                is_saved: self.is_saved(),
                can_try: self.trial(view).is_some(),
                is_previewed: self.preview.is_wanted(),
            };
            bar.show(ui)
        });
        match asked.inner? {
            TopBarRequest::Undo => self.step(false),
            TopBarRequest::Redo => self.step(true),
            TopBarRequest::Save => {
                self.save(view.library);
            }
            TopBarRequest::Try => return self.attempt(view),
            TopBarRequest::Preview => self.preview.toggle(),
        }
        None
    }

    /// Asks what becomes of the changes, and tells whether the player leaves.
    fn ask(&mut self, ui: &Ui, view: &ContentEditorView) -> bool {
        let Some(opened) = self.opened.as_ref().filter(|_| self.is_leaving) else {
            return false;
        };
        let dialog = UnsavedDialog {
            texts: view.texts,
            name: opened.modification.name(&view.library.languages),
        };
        let Some(answer) = dialog.show(ui) else {
            return false;
        };
        self.is_leaving = false;
        match answer {
            UnsavedAnswer::Save => self.save(view.library),
            UnsavedAnswer::Discard => true,
            UnsavedAnswer::Stay => false,
        }
    }

    /// What tries the definition that is shown, if something can.
    fn trial<'a>(&self, view: &ContentEditorView<'a>) -> Option<&'a FormTrial> {
        self.form(view)?.trial_from(self.page)
    }

    /// How the definition that is shown is laid out, if it is there.
    fn form<'a>(&self, view: &ContentEditorView<'a>) -> Option<&'a FormDefinition> {
        let key = self.shown.as_ref()?;
        self.opened.as_ref()?.bench.table(key)?;
        view.library
            .forms
            .values()
            .find(|form| form.kind == Some(key.kind))
    }

    /// What the game shows of the definition, if a form tells it and the player wants it.
    fn previewed<'a>(&self, view: &ContentEditorView<'a>) -> Option<&'a FormPreview> {
        let preview = self.form(view)?.preview_beside(self.page)?;
        (!preview.is_only_heard).then_some(preview)
    }

    /// Asks to play with the definition that is shown, if the game can use all of them.
    fn attempt(&mut self, view: &ContentEditorView) -> Option<ContentRequest> {
        let trial = self.trial(view)?;
        let (opened, key) = self.opened.as_ref().zip(self.shown.as_ref())?;
        let parts = self.previewed(view).map_or(&[][..], |preview| &preview.parts);
        let arguments = self.preview.names(&key.id, parts).table(&trial.arguments);
        let library = self
            .check
            .settle(&opened.bench, &opened.modification, &view.library.paths)?;
        let subject = PreviewSubject {
            library: Arc::clone(library),
            screen: trial.screen.clone(),
            arguments,
        };
        match subject.first() {
            Ok(first) => Some(ContentRequest::Try(ContentTrial {
                library: subject.library,
                first,
                ends_at: trial.ends_at.clone(),
            })),
            Err(error) => {
                self.failure = Some(causes(&*error));
                None
            }
        }
    }

    /// Goes to the state before, or to the one after.
    fn step(&mut self, is_forward: bool) {
        let Some(opened) = &mut self.opened else {
            return;
        };
        let bench = &mut opened.bench;
        let outcome = if is_forward { bench.redo() } else { bench.undo() };
        if let Err(error) = outcome {
            self.fail(&error.into());
        }
    }

    fn take_shortcuts(&mut self, ui: &Ui, view: &ContentEditorView) {
        let pressed = |shortcut| ui.input_mut(|input| input.consume_shortcut(&shortcut));
        if pressed(UNDO) {
            self.step(false);
        }
        if pressed(REDO) {
            self.step(true);
        }
        if pressed(SAVE) {
            self.save(view.library);
        }
    }

    fn show_list(&mut self, ui: &mut Ui, view: &ContentEditorView) -> Option<ListRequest> {
        let opened = self.opened.as_ref()?;
        let names = ValueNames {
            bench: &opened.bench,
            forms: &view.library.forms,
            texts: view.texts,
            shelf: &self.choices,
            library: view.library,
        };
        let mut kinds: Vec<_> = view
            .library
            .forms
            .values()
            .filter(|form| form.kind.is_some())
            .collect();
        kinds.sort_by_key(|form| form.order);
        let kinds: Vec<_> = kinds.iter().filter_map(|form| form.kind).collect();
        self.list.show(ui, names, &kinds, self.shown.as_ref())
    }

    fn obey(&mut self, asked: Option<ListRequest>, view: &ContentEditorView) {
        match asked {
            Some(ListRequest::Open(key)) => self.open(key),
            Some(ListRequest::New) => {
                let kind = self.list.kind;
                let form = view.library.forms.values().find(|form| form.kind == Some(kind));
                let shown = self.shown.as_ref().filter(|key| key.kind == kind);
                let usual = || form?.start.as_ref()?.base.clone();
                let base = shown.map(|key| key.id.clone()).or_else(usual);
                self.dialog = Some(NewDialog::new(kind, base));
            }
            None => {}
        }
    }

    /// Asks for a new definition, and gives what makes it.
    fn show_dialog(&mut self, ui: &Ui, view: &ContentEditorView) -> Vec<BenchChange> {
        let Some((dialog, opened)) = self.dialog.as_mut().zip(self.opened.as_ref()) else {
            return Vec::new();
        };
        let names = ValueNames {
            bench: &opened.bench,
            forms: &view.library.forms,
            texts: view.texts,
            shelf: &self.choices,
            library: view.library,
        };
        let known = self.choices.definitions(self.list.kind, names);
        match dialog.show(ui, names, &known) {
            None => Vec::new(),
            Some(NewAnswer::Leave) => {
                self.dialog = None;
                Vec::new()
            }
            Some(NewAnswer::Make(key, changes)) => {
                self.dialog = None;
                self.open(key);
                changes
            }
        }
    }

    /// Draws the pages of the definition that is shown, and what is wrong.
    fn show_definition(&mut self, ui: &mut Ui, view: &ContentEditorView, answer: &mut FormAnswer) {
        if let Some(failure) = &self.failure {
            ui.colored_label(ui.visuals().error_fg_color, failure);
        }
        self.show_problem(ui, view);
        let Some((opened, key)) = self.opened.as_ref().zip(self.shown.clone()) else {
            return;
        };
        let names = ValueNames {
            bench: &opened.bench,
            forms: &view.library.forms,
            texts: view.texts,
            shelf: &self.choices,
            library: view.library,
        };
        if opened.bench.table(&key).is_none() {
            return;
        }
        let fields = FormView {
            names,
            knowledge: &opened.knowledge,
            watched: self.previewed(view).map_or(&[], |preview| &preview.parts),
            heard: self.heard.heard(),
        };
        ui.horizontal(|ui| {
            ui.label(RichText::new(names.definition(&key)).size(TITLE_SIZE).strong());
            ui.weak(key.id.to_string());
            fields.show_player(ui, HeardItem::whole(key.clone()), answer);
        });
        let form = view
            .library
            .forms
            .values()
            .find(|form| form.kind == Some(key.kind));
        let pages = form.map_or(&[][..], |form: &FormDefinition| &form.pages);
        ui.horizontal_wrapped(|ui| {
            for (position, page) in pages.iter().enumerate() {
                ui.selectable_value(&mut self.page, position, names.field(&page.name));
            }
            ui.selectable_value(&mut self.page, pages.len(), view.texts.interface("everything"));
        });
        self.page = self.page.min(pages.len());
        ui.separator();
        let salt = (key.to_string(), self.page);
        ScrollArea::vertical()
            .auto_shrink(false)
            .id_salt(salt)
            .show(ui, |ui| match pages.get(self.page) {
                Some(page) => fields.show_page(ui, &key, page, answer),
                None => fields.show_everything(ui, &key, answer),
            });
    }

    /// Tells why the game cannot use the definitions, a click going to the one that is not valid.
    fn show_problem(&mut self, ui: &mut Ui, view: &ContentEditorView) {
        let Some((problem, opened)) = self.check.problem().zip(self.opened.as_ref()) else {
            return;
        };
        let names = ValueNames {
            bench: &opened.bench,
            forms: &view.library.forms,
            texts: view.texts,
            shelf: &self.choices,
            library: view.library,
        };
        let told = RichText::new(problem.told(names)).color(ui.visuals().error_fg_color);
        let line = ui.add(egui::Label::new(told).wrap().sense(egui::Sense::click()));
        ui.add(egui::Label::new(RichText::new(&problem.detail).weak().small()).wrap());
        if line.clicked()
            && let Some(key) = problem.key.clone()
        {
            self.open(key);
        }
    }
}
