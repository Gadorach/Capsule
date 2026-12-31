use std::collections::BTreeSet;
use std::iter;
use std::path::Path;
use std::time::Instant;

use anyhow::Error;
use capsule_content::asset::ChangedFiles;
use capsule_content::definition::DefinitionKind;
use capsule_content::definition::common::DefinitionId;
use capsule_content::layer::DefinitionKey;
use capsule_content::library::ContentLibrary;
use capsule_render::renderer::DrawTarget;
use egui::{CentralPanel, Id, LayerId, Panel, Ui, UiBuilder};
use wgpu::CommandEncoder;

use super::{Departure, EditorPlace, EditorStrip, EditorTab, StripRequest, WorkshopRequest, WorkshopView};
use crate::activity::GameSession;
use crate::content_editor::{ContentEditor, ContentEditorView, ContentQuestion, ContentRequest};
use crate::drawing::{PictureOptions, PicturePainter};
use crate::editor::{
    EditedMod, EditorError, EditorFolders, EditorQuestion, EditorRequest, EditorView, MenuEditor, NextScreen,
};
use crate::free_view::ViewKey;
use crate::interface::InterfaceTexts;
use crate::model_editor::{ModelEditor, ModelEditorView, ModelQuestion, ModelRequest};
use crate::panel_look::PanelStyle;
use crate::program::FileQuestion;
use crate::report::causes;
use crate::screen::ScreenView;
use crate::script_editor::{ScriptEditor, ScriptEditorView};

const STRIP_HEIGHT: f32 = 34.0;

/// The editors of the game, one of which is shown.
#[derive(Debug, Default)]
pub struct Workshop {
    tab: EditorTab,
    content: Option<ContentEditor>,
    screens: Option<MenuEditor>,
    scripts: Option<ScriptEditor>,
    models: Option<ModelEditor>,
    /// What the player goes to, until its editor shows it.
    place: Option<EditorPlace>,
    /// Name of the mod that receives what is written, once it is known.
    receiver: Option<String>,
    /// Name of a new mod, while it is written.
    new_name: String,
    /// Where the player goes once they have said what becomes of what is not written.
    departure: Option<Departure>,
    /// The mods that have something that the game has not read.
    ahead: BTreeSet<DefinitionId>,
    /// The screen that is shown once the game has read them.
    next: Option<NextScreen>,
    /// Whether the editor of the content has not read what the mod that receives has now.
    is_content_behind: bool,
    /// The files whose models are not what the game has read any more.
    changed: ChangedFiles,
    /// Lines of the window over the editor that is shown, in pixels.
    top: u32,
    /// Why the last thing the game was asked could not be done.
    failure: Option<String>,
}

impl Workshop {
    /// Opens the window on an editor.
    pub fn on(tab: EditorTab) -> Self {
        Self {
            tab,
            ..Self::default()
        }
    }

    /// Shows something, once its editor is ready.
    pub fn go_to(&mut self, place: EditorPlace) {
        self.tab = place.tab();
        self.place = Some(place);
    }

    /// Whether another thread makes something that the player waits for.
    pub fn is_busy(&self) -> bool {
        self.place.is_some() || self.content.as_ref().is_some_and(ContentEditor::is_busy)
    }

    /// The editor that is shown.
    pub const fn tab(&self) -> EditorTab {
        self.tab
    }

    /// Lines of the window over the picture of the game, in pixels.
    pub const fn top(&self) -> u32 {
        self.top
    }

    /// Whether the editor that is shown covers the game with its own space.
    pub fn is_modelling(&self) -> bool {
        match self.tab {
            EditorTab::Models => self.models.is_some(),
            EditorTab::Screens => self.screens.as_ref().is_some_and(MenuEditor::is_in_space),
            EditorTab::Content | EditorTab::Scripts => false,
        }
    }

    /// Makes what the editor that is shown plays by itself go on until a moment.
    pub fn advance(&mut self, now: Instant) {
        if self.tab != EditorTab::Content {
            return self.rest();
        }
        if let Some(editor) = &mut self.content {
            editor.advance(now);
        }
    }

    /// Stops what is heard of what the editors play by themselves, while something else is shown.
    pub fn rest(&mut self) {
        if let Some(editor) = &mut self.content {
            editor.rest();
        }
    }

    /// Where the picture that the editor plays by itself is and how it is made, if there is one.
    pub fn picture(&self, resolution: u32) -> Option<PictureOptions> {
        let editor = self.content.as_ref().filter(|_| self.tab == EditorTab::Content);
        editor?.picture(resolution)
    }

    /// Whether the game goes on under the editor that is shown.
    pub fn is_rehearsing(&self) -> bool {
        let is_running = || self.screens.as_ref().is_some_and(MenuEditor::is_running);
        self.tab == EditorTab::Screens && is_running()
    }

    /// Whether the editor that is shown takes the keys of the keypad.
    pub fn takes_keypad(&self) -> bool {
        match self.tab {
            EditorTab::Models => self.models.as_ref().is_some_and(ModelEditor::takes_keypad),
            EditorTab::Screens => self.screens.as_ref().is_some_and(MenuEditor::takes_keypad),
            EditorTab::Content | EditorTab::Scripts => false,
        }
    }

    /// Gives the editor that is shown what a key of the keypad asks.
    pub fn press(&mut self, key: ViewKey) {
        match self.tab {
            EditorTab::Models => self.models.iter_mut().for_each(|editor| editor.press(key)),
            EditorTab::Screens => self.screens.iter_mut().for_each(|editor| editor.press(key)),
            EditorTab::Content | EditorTab::Scripts => {}
        }
    }

    /// Gives the editor of the content the file the player has chosen.
    pub fn answer_content(&mut self, question: &ContentQuestion, path: &Path) {
        if let Some(editor) = &mut self.content {
            editor.answer(question, path);
        }
    }

    /// Gives the editor of the screens the file or the folder the player has chosen.
    pub fn answer_screens(&mut self, question: EditorQuestion, path: &Path) {
        if let Some(editor) = &mut self.screens {
            editor.answer(question, path);
        }
    }

    /// Gives the editor of the models the file the player has chosen.
    pub fn answer_models(&mut self, question: ModelQuestion, path: &Path) {
        if let Some(editor) = &mut self.models {
            editor.answer(question, path);
        }
    }

    /// Leaves the window, and gives the files whose models are not what the game has read any more.
    pub fn end(mut self) -> ChangedFiles {
        self.put_models_away();
        self.changed
    }

    /// Closes the editor of the models, whose changes stay known.
    fn put_models_away(&mut self) {
        if let Some(editor) = self.models.take() {
            self.changed.extend(editor.changed().clone());
        }
    }

    /// Tells why what was asked is impossible.
    pub fn report(&mut self, failure: String) {
        self.failure = Some(failure);
        self.next = None;
    }

    /// Tells that the game has read what the mods had, the editors that knew the game before being closed.
    ///
    /// The one of the screens stays as it is, and gives the screen that is to be shown again.
    pub fn catch_up(&mut self) -> Option<NextScreen> {
        if let Some(editor) = &mut self.screens {
            editor.catch_up();
        }
        (self.scripts, self.models) = (None, None);
        self.ahead.clear();
        self.changed = ChangedFiles::default();
        self.next.take()
    }

    /// Writes what is left of the screens, of the scripts and of the content, as the program ends.
    pub fn save(&mut self, session: &mut GameSession, folders: &EditorFolders, texts: &InterfaceTexts) {
        if let Some(editor) = self.content.as_mut().filter(|editor| !editor.is_saved()) {
            editor.save(session.library());
        }
        let Ok(receiver) = self.receiver_of(session, folders) else {
            return;
        };
        if let Some(editor) = self.screens.as_mut().filter(|editor| !editor.is_saved()) {
            editor.save(session.library(), folders, texts, &receiver);
        }
        if let Some(editor) = self.scripts.as_mut().filter(|editor| !editor.is_saved()) {
            editor.save(&mut ScriptEditorView {
                session,
                texts,
                folders,
                receiver: &receiver,
            });
        }
    }

    /// The mod that receives what is written.
    fn receiver_of(&self, session: &GameSession, folders: &EditorFolders) -> Result<EditedMod, EditorError> {
        let name = self.receiver.as_deref().unwrap_or_default();
        EditedMod::named(name, &folders.mods, &session.library().modifications)
    }

    /// Goes back from what is tried to the scripts, because they cannot go on.
    pub fn fail(&mut self, error: &Error, session: &mut GameSession) {
        if let Some(editor) = &mut self.scripts {
            editor.fail(error, session);
        }
    }

    /// Leaves what is being done in the editor, or the window when there is nothing to leave.
    pub fn leave(&mut self) -> Option<WorkshopRequest> {
        let is_quiet = match self.tab {
            EditorTab::Content => self.content.as_mut().is_none_or(ContentEditor::leave),
            EditorTab::Screens => self.screens.as_mut().is_none_or(MenuEditor::leave),
            EditorTab::Scripts => self.scripts.as_mut().is_none_or(ScriptEditor::leave),
            EditorTab::Models => self.models.as_mut().is_none_or(ModelEditor::leave),
        };
        is_quiet.then(|| self.depart(Departure::Game)).flatten()
    }

    /// Asks what becomes of what is not written before the program ends, and tells whether nothing is.
    pub fn quit(&mut self) -> bool {
        self.depart(Departure::Desktop).is_some()
    }

    /// Makes an editor ask what becomes of what it has not written, and tells whether there is nothing.
    fn close(&mut self, tab: EditorTab) -> bool {
        match tab {
            EditorTab::Content => self.content.as_mut().is_none_or(ContentEditor::close),
            EditorTab::Screens => self.screens.as_mut().is_none_or(MenuEditor::close),
            EditorTab::Scripts => self.scripts.as_mut().is_none_or(ScriptEditor::close),
            EditorTab::Models => self.models.as_mut().is_none_or(ModelEditor::close),
        }
    }

    /// Goes out, or shows the first editor that has something left to write, which asks what becomes of it.
    fn depart(&mut self, departure: Departure) -> Option<WorkshopRequest> {
        self.departure = Some(departure);
        // The one that is shown asks first.
        for tab in iter::once(self.tab).chain(EditorTab::ALL.map(|(tab, _)| tab)) {
            // These two know what the game reads again.
            let stays =
                departure == Departure::Screen && matches!(tab, EditorTab::Content | EditorTab::Screens);
            if !stays && !self.close(tab) {
                self.tab = tab;
                return None;
            }
        }
        Some(match departure {
            Departure::Desktop => WorkshopRequest::Quit,
            Departure::Game => WorkshopRequest::Close(std::mem::take(&mut self.ahead)),
            Departure::Screen => {
                self.tab = EditorTab::Screens;
                WorkshopRequest::Reload(self.ahead.clone())
            }
        })
    }

    /// Asks the game to read what the mods have, if there is something it has not read and nothing is lost.
    fn reload(&mut self, view: &WorkshopView) -> Option<WorkshopRequest> {
        if self.ahead.is_empty() || !self.is_saved() || view.is_loading {
            return None;
        }
        let shown = view.session.shown().filter(|_| self.screens.is_some());
        let shown = shown.map(|(screen, arguments)| NextScreen {
            screen,
            arguments,
            ahead: None,
        });
        self.next = self.next.take().or(shown);
        Some(WorkshopRequest::Reload(self.ahead.clone()))
    }

    /// Remembers that something has been written into the mod, by another editor than the one of the content.
    fn follow_writing(&mut self, library: &ContentLibrary, receiver: &EditedMod) {
        self.is_content_behind = true;
        // The game has it, unless it does not have the mod.
        if receiver.exists() && !library.modifications.is_on(receiver.id()) {
            self.ahead.insert(receiver.id().clone());
        }
    }

    /// Goes where the player was going, once they have said what becomes of an editor.
    fn go_on(&mut self) -> Option<WorkshopRequest> {
        self.depart(self.departure?)
    }

    /// Draws what is under the editor that is shown, if it is not the game.
    pub fn draw(
        &self,
        painter: &mut PicturePainter,
        encoder: &mut CommandEncoder,
        target: DrawTarget,
        screen: Option<&ScreenView>,
    ) -> bool {
        match self.tab {
            EditorTab::Content => {
                let editor = self.content.as_ref();
                return editor.is_some_and(|editor| editor.draw(painter, encoder, target));
            }
            EditorTab::Screens if self.is_modelling() => {
                self.screens
                    .iter()
                    .for_each(|editor| editor.draw(painter, encoder, target, screen));
            }
            EditorTab::Models => {
                self.models
                    .iter()
                    .for_each(|editor| editor.draw(painter, encoder, target));
            }
            EditorTab::Screens | EditorTab::Scripts => {}
        }
        self.is_modelling()
    }

    /// Draws the window, and follows what the player does.
    pub fn show(&mut self, ui: &Ui, view: &mut WorkshopView) -> Option<WorkshopRequest> {
        if let Some(editor) = &mut self.scripts {
            editor.settle(view.session);
        }
        let known = self.receiver_of(view.session, view.folders);
        if let Ok(receiver) = &known
            && view.session.is_trying()
        {
            // What is tried has the whole window.
            self.top = 0;
            return self.show_scripts(ui, view, receiver);
        }
        let context = ui.ctx();
        let builder = UiBuilder::new()
            .max_rect(context.content_rect())
            .layer_id(LayerId::background());
        let (mut ui, asked) = PanelStyle::with(context, || {
            let mut ui = Ui::new(context.clone(), Id::unique("editors"), builder);
            let asked = self.show_strip(&mut ui, view);
            (ui, asked)
        });
        self.top = (STRIP_HEIGHT * context.pixels_per_point()).round() as u32;
        let request = match asked {
            Some(StripRequest::Turn(tab)) => {
                self.tab = tab;
                self.reload(view)
            }
            Some(StripRequest::Receive(name)) => {
                self.receiver = Some(name);
                self.is_content_behind = true;
                self.reload(view)
            }
            Some(StripRequest::Close) => {
                self.next = None;
                self.depart(Departure::Game)
            }
            None => None,
        };
        if request.is_some() {
            return request;
        }
        match self.receiver_of(view.session, view.folders) {
            Ok(receiver) => self.show_editor(&mut ui, view, &receiver),
            Err(error) => {
                self.failure = Some(causes(&error));
                None
            }
        }
    }

    /// Whether the screens, the scripts and the models, which the editors know as the game does, have nothing left to write.
    fn is_saved(&mut self) -> bool {
        let is_saved = self.screens.as_ref().is_none_or(MenuEditor::is_saved)
            && self.scripts.as_ref().is_none_or(ScriptEditor::is_saved);
        is_saved && self.models.as_mut().is_none_or(ModelEditor::is_saved)
    }

    fn show_strip(&mut self, ui: &mut Ui, view: &WorkshopView) -> Option<StripRequest> {
        let receiver = self
            .receiver
            .get_or_insert_with(|| view.texts.interface("my_changes").to_owned());
        let mut receivers = names_of(view.session.library(), &view.folders.mods);
        if !receivers.contains(receiver) {
            receivers.insert(0, receiver.clone());
        }
        let strip = EditorStrip {
            texts: view.texts,
            tab: self.tab,
            has_screen: view.session.screen().is_some(),
            receivers: &receivers,
            receiver,
            is_free: self.content.as_ref().is_none_or(ContentEditor::is_saved)
                && self.scripts.as_ref().is_none_or(ScriptEditor::is_saved),
            is_loading: view.is_loading,
        };
        let panel = Panel::top("editor strip")
            .exact_size(STRIP_HEIGHT)
            .resizable(false)
            .frame(PanelStyle::frame());
        let request = panel.show(ui, |ui| strip.show(ui, &mut self.new_name)).inner;
        if let Some(failure) = self.failure.clone() {
            let panel = Panel::top("editor failure").frame(PanelStyle::frame());
            panel.show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(ui.visuals().error_fg_color, failure);
                    if ui.button(view.texts.interface("close")).clicked() {
                        self.failure = None;
                    }
                });
            });
        }
        request
    }

    fn show_editor(
        &mut self,
        ui: &mut Ui,
        view: &mut WorkshopView,
        receiver: &EditedMod,
    ) -> Option<WorkshopRequest> {
        // The other editors know the game as it was when they were opened.
        if view.is_loading && self.tab != EditorTab::Content && !self.ahead.is_empty() {
            let context = ui.ctx().clone();
            PanelStyle::with(&context, || {
                let panel = CentralPanel::default().frame(PanelStyle::frame());
                panel.show(ui, |ui| ui.centered_and_justified(Ui::spinner));
            });
            return None;
        }
        match self.tab {
            EditorTab::Content => self.show_content(ui, view, receiver),
            EditorTab::Screens => self.show_screens(ui, view, receiver),
            EditorTab::Scripts => self.show_scripts(ui, view, receiver),
            EditorTab::Models => self.show_models(ui, view, receiver),
        }
    }

    fn show_content(
        &mut self,
        ui: &Ui,
        view: &WorkshopView,
        receiver: &EditedMod,
    ) -> Option<WorkshopRequest> {
        let context = ui.ctx();
        let window = context.content_rect().size() * context.pixels_per_point();
        let content = ContentEditorView {
            library: view.session.library(),
            session: view.session,
            models: view.models,
            levels: view.levels,
            window: [window.x, window.y].map(|length| length.round().max(1.0) as u32),
            texts: view.texts,
        };
        let editor = self.content.get_or_insert_with(|| {
            self.is_content_behind = false;
            ContentEditor::new(receiver, content.library)
        });
        if self.is_content_behind && editor.is_saved() {
            self.is_content_behind = false;
            editor.read(receiver, content.library);
        }
        if let Some(EditorPlace::Definition { key, page }) = self.place.take() {
            editor.open(key);
            editor.turn_to(page);
        }
        let request = editor.show(ui, &content);
        if editor.take_written() {
            self.ahead.extend(editor.modification().cloned());
        }
        match request? {
            ContentRequest::Ask(question) => Some(WorkshopRequest::Choose(FileQuestion::Content(question))),
            ContentRequest::Try(trial) => Some(WorkshopRequest::Try(trial)),
            ContentRequest::Show(place) => {
                self.go_to(EditorPlace::Model(place));
                self.reload(view)
            }
            ContentRequest::Close => {
                self.content = None;
                self.go_on()
            }
        }
    }

    fn show_screens(
        &mut self,
        ui: &Ui,
        view: &mut WorkshopView,
        receiver: &EditedMod,
    ) -> Option<WorkshopRequest> {
        let place = self.place.take();
        if self.screens.is_none() {
            let screen = view.session.screen()?;
            self.screens = Some(MenuEditor::new(view.session.library(), screen, view.texts));
        }
        let editor = self.screens.as_mut()?;
        if let Some(EditorPlace::Screen { piece, is_in_space }) = place {
            editor.show_space(is_in_space);
            piece.into_iter().for_each(|piece| editor.select(piece));
        }
        let mut view = EditorView {
            session: view.session,
            texts: view.texts,
            layout: view.layout,
            folders: view.folders,
            receiver,
        };
        let request = editor.show(ui, &mut view);
        if editor.take_written() {
            self.follow_writing(view.session.library(), receiver);
        }
        match request? {
            EditorRequest::Ask(question) => Some(WorkshopRequest::Choose(FileQuestion::Editor(question))),
            EditorRequest::Show(mut next) => match next.ahead.take() {
                None => Some(WorkshopRequest::Show(next)),
                Some(modification) => {
                    self.is_content_behind = true;
                    self.ahead.insert(modification);
                    self.next = Some(next);
                    self.depart(Departure::Screen)
                }
            },
            EditorRequest::Close => {
                self.screens = None;
                self.go_on()
            }
        }
    }

    fn show_scripts(
        &mut self,
        ui: &Ui,
        view: &mut WorkshopView,
        receiver: &EditedMod,
    ) -> Option<WorkshopRequest> {
        let editor = self.scripts.get_or_insert_with(|| {
            let mut editor = ScriptEditor::new(view.session.library());
            if let Some(screen) = view.session.screen() {
                editor.open(DefinitionKey {
                    kind: DefinitionKind::Screen,
                    id: screen.id().clone(),
                });
            }
            editor
        });
        if let Some(EditorPlace::Script { key, line }) = self.place.take() {
            editor.open_at(key, line);
        }
        let mut view = ScriptEditorView {
            session: view.session,
            texts: view.texts,
            folders: view.folders,
            receiver,
        };
        let is_left = editor.show(ui, &mut view);
        if editor.take_written() {
            self.follow_writing(view.session.library(), receiver);
        }
        if !is_left {
            return None;
        }
        self.scripts = None;
        self.go_on()
    }

    fn show_models(&mut self, ui: &Ui, view: &WorkshopView, receiver: &EditedMod) -> Option<WorkshopRequest> {
        let library = view.session.library();
        let editor = self
            .models
            .get_or_insert_with(|| ModelEditor::new(library, view.texts));
        let view = ModelEditorView {
            library,
            texts: view.texts,
            models: view.models,
            mods: &view.folders.mods,
            receiver,
        };
        if let Some(EditorPlace::Model(place)) = self.place.take()
            && !editor.go_to(&place, &view)
        {
            self.failure = Some(view.texts.interface("no_model").replace("{name}", &place.name));
        }
        let request = editor.show(ui, &view);
        if editor.take_written() {
            self.follow_writing(library, receiver);
            self.content.iter_mut().for_each(ContentEditor::follow_models);
        }
        match request? {
            ModelRequest::Ask(question) => Some(WorkshopRequest::Choose(FileQuestion::Model(question))),
            ModelRequest::Close => {
                self.put_models_away();
                self.go_on()
            }
        }
    }
}

/// Names of the mods of the player.
fn names_of(library: &ContentLibrary, folder: &Path) -> Vec<String> {
    let known = &library.modifications;
    let known = known.loaded.iter().chain(&known.idle);
    let own = known.filter(|known| known.folder.starts_with(folder));
    let languages = || library.languages.iter().map(String::as_str);
    own.map(|known| known.manifest.name.in_languages(languages()).to_owned())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(name: &str) -> DefinitionId {
        name.parse().expect("a name")
    }

    /// A window whose editor of the screens has made one, in a mod that the game has not read.
    fn after_new_screen() -> Workshop {
        Workshop {
            tab: EditorTab::Scripts,
            ahead: [id("own_screens")].into(),
            next: Some(NextScreen {
                screen: id("test_room"),
                arguments: Default::default(),
                ahead: None,
            }),
            ..Workshop::default()
        }
    }

    #[test]
    fn a_new_screen_waits_until_the_game_has_read_it() {
        let mut workshop = after_new_screen();
        let request = workshop.depart(Departure::Screen);
        let Some(WorkshopRequest::Reload(modifications)) = request else {
            panic!("the game does not read the mod: {request:?}");
        };
        assert_eq!(modifications, [id("own_screens")].into());
        assert_eq!(workshop.tab(), EditorTab::Screens);
        // The mod stays to be read until it is.
        assert_eq!(workshop.ahead, modifications);
        let next = workshop.catch_up().expect("the new screen");
        assert_eq!(next.screen, id("test_room"));
        assert!(workshop.ahead.is_empty() && workshop.catch_up().is_none());
    }

    #[test]
    fn a_content_that_is_refused_shows_no_new_screen() {
        let mut workshop = after_new_screen();
        workshop.report("a mistake".to_owned());
        assert!(workshop.next.is_none());
        let request = workshop.depart(Departure::Game);
        assert!(matches!(request, Some(WorkshopRequest::Close(ahead)) if ahead.len() == 1));
    }
}
