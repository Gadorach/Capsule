use std::path::{Path, PathBuf};

use capsule_content::asset::ChangedFiles;
use capsule_content::library::ContentLibrary;
use capsule_modelling::outline::NodeSelection;
use capsule_modelling::session::EditMode;
use capsule_render::renderer::DrawTarget;
use egui::{
    CentralPanel, Context, FocusDirection, Frame, Id, Key, LayerId, Margin, Modifiers, Panel, Rect, Ui,
    UiBuilder,
};
use tracing::{info, warn};
use wgpu::CommandEncoder;

use super::catalogue::{
    CatalogueChoice, CatalogueContent, CatalogueOutcome, CataloguePanel, ModelCatalogue, ModelKind,
};
use super::files::{ModelQuestion, follow_file};
use super::opened::{Notice, OpenedModel};
use super::panels::{
    ImagePanel, OperationPanel, OutlinePanel, PropertiesPanel, TimelinePanel, ToolBar, ToolBarRequest,
    WorkBar,
};
use super::playing_time::playing_time;
use super::saving::{Departure, ModelOwner};
use super::viewport::{Shading, Viewport};
use super::work::WorkTools;
use super::{HeldKeys, ModelEditorView, ModelPlace, ModelRequest};
use crate::added_files::AddedFile;
use crate::drawing::PicturePainter;
use crate::editor::file_identifier;
use crate::free_view::ViewKey;
use crate::interface::InterfaceTexts;
use crate::panel_look::{PanelStyle, SaveNotice, UnsavedAnswer, UnsavedDialog};

const TOOL_BAR_HEIGHT: f32 = 40.0;
const WORK_BAR_HEIGHT: f32 = 36.0;
const TIMELINE_HEIGHT: f32 = 44.0;
/// Height of the movement with its keys.
const KEYS_HEIGHT: f32 = 230.0;
const LEAST_KEYS: f32 = 90.0;
/// Largest share of the height the keys have.
const LARGEST_KEYS: f32 = 0.6;
/// The one they have until the player changes it, in a low window.
const USUAL_KEYS: f32 = 0.35;
const SIDE_WIDTH: f32 = 300.0;
const SIDE_WIDTHS: [f32; 2] = [220.0, 520.0];
const IMAGE_WIDTH: f32 = 460.0;
const IMAGE_WIDTHS: [f32; 2] = [240.0, 1200.0];
/// Largest share of the width of the window a panel on a side has.
const LARGEST_SIDE: f32 = 0.45;
/// Largest share when there is one on each side.
const SMALLEST_SIDE: f32 = 0.36;
/// Height of the properties, under the tree.
const PROPERTIES_HEIGHT: f32 = 300.0;
const LEAST_PROPERTIES: f32 = 80.0;
/// Largest share of the height the properties have.
const LARGEST_PROPERTIES: f32 = 0.7;
/// The one they have until the player changes it.
const USUAL_PROPERTIES: f32 = 0.5;

/// Opens a model of the game, and shows what it is made of.
#[derive(Debug)]
pub struct ModelEditor {
    catalogue: ModelCatalogue,
    /// The choice of a model, while it is open.
    chooser: Option<CataloguePanel>,
    opened: Option<OpenedModel>,
    viewport: Viewport,
    tools: WorkTools,
    image: ImagePanel,
    outline: OutlinePanel,
    timeline: TimelinePanel,
    /// Why the last model could not be opened.
    failure: Option<String>,
    /// Pixels of the longest side a picture can have.
    longest_side: usize,
    /// What became of the changes the last time they were written.
    notice: Option<SaveNotice>,
    /// Where the player goes once they have said what becomes of the changes.
    departure: Option<Departure>,
    /// The files that have been written since the editor is open.
    changed: ChangedFiles,
    /// Whether the mod has something that it did not have the last time it was asked.
    has_written: bool,
    /// The file that the player adds to the models of the game.
    coming: Option<PathBuf>,
}

impl ModelEditor {
    /// Opens the editor on the choice of a model.
    pub fn new(library: &ContentLibrary, texts: &InterfaceTexts) -> Self {
        Self {
            catalogue: ModelCatalogue::new(library, texts),
            chooser: Some(CataloguePanel::default()),
            opened: None,
            viewport: Viewport::default(),
            tools: WorkTools::default(),
            image: ImagePanel::default(),
            outline: OutlinePanel::default(),
            timeline: TimelinePanel::default(),
            failure: None,
            longest_side: usize::MAX,
            notice: None,
            departure: None,
            changed: ChangedFiles::default(),
            has_written: false,
            coming: None,
        }
    }

    /// The files whose models are not what the game has read any more.
    pub const fn changed(&self) -> &ChangedFiles {
        &self.changed
    }

    /// Takes whether the mod has something new since the last call.
    pub const fn take_written(&mut self) -> bool {
        std::mem::replace(&mut self.has_written, false)
    }

    /// Asks what becomes of the changes that are not written before the editor is left, and tells whether there are none.
    pub fn close(&mut self) -> bool {
        self.depart(Departure::Outside).is_some()
    }

    /// Whether the files have everything that has been changed.
    pub fn is_saved(&mut self) -> bool {
        let is_written = |opened: &mut OpenedModel| opened.saving.is_written(opened.session.document());
        self.opened.as_mut().is_none_or(is_written)
    }

    /// Goes somewhere, once the player has said what becomes of the changes that are not written.
    fn depart(&mut self, departure: Departure) -> Option<Departure> {
        let Some(opened) = &mut self.opened else {
            return Some(departure);
        };
        opened.session.confirm();
        if opened.saving.is_written(opened.session.document()) {
            return Some(departure);
        }
        self.departure = Some(departure);
        None
    }

    /// Writes what has been changed, and tells whether it is written.
    fn save(&mut self, view: &ModelEditorView) -> bool {
        let Some(opened) = &mut self.opened else {
            return true;
        };
        opened.session.confirm();
        let owner = ModelOwner {
            receiver: view.receiver,
            mods: view.mods,
        };
        let written = opened
            .saving
            .write(opened.session.document(), view.library, owner);
        match written {
            Ok(changed) => {
                info!(model = opened.name, "model saved");
                self.changed.extend(changed);
                self.notice = Some(SaveNotice::Saved);
                self.has_written = true;
                true
            }
            Err(error) => {
                let error = anyhow::Error::from(error);
                warn!(model = opened.name, "the model cannot be saved: {error:?}");
                self.notice = Some(SaveNotice::Failed(format!("{error:#}")));
                false
            }
        }
    }

    /// Gives the model back as it is without any change of the player.
    fn restore(&mut self, view: &ModelEditorView) {
        let Some(opened) = &mut self.opened else {
            return;
        };
        let base = opened.saving.base().clone();
        opened.session.change("original", |state| {
            state.document = base;
            state.nodes = NodeSelection::default();
            state.mode = EditMode::Objects;
        });
        opened.session.end_change();
        self.save(view);
    }

    /// Adds a file of the player to the models of the game, and goes to it.
    fn add_model(&mut self, path: &Path, view: &ModelEditorView) -> Option<Departure> {
        match AddedFile::model(path, view.receiver, view.library) {
            Ok(AddedFile { name }) => {
                info!(model = name.as_str(), "model added");
                self.failure = None;
                self.has_written = true;
                self.catalogue = ModelCatalogue::new(view.library, view.texts);
                let choice = self.catalogue.named(name.as_str())?;
                self.chooser = Some(CataloguePanel::on(ModelKind::Mod, choice));
                return self.depart(Departure::Model(choice, None));
            }
            Err(error) => {
                let error = anyhow::Error::from(error);
                warn!(path = %path.display(), "the model cannot be added: {error:?}");
                self.failure = Some(format!("{error:#}"));
            }
        }
        None
    }

    /// Asks what becomes of the changes, and gives where the player goes once they have said it.
    fn ask(&mut self, ui: &Ui, view: &ModelEditorView) -> Option<Departure> {
        let departure = self.departure?;
        let dialog = UnsavedDialog {
            texts: view.texts,
            name: self.opened.as_ref().map_or("", |opened| &opened.name),
        };
        let answer = dialog.show(ui)?;
        self.departure = None;
        let goes = match answer {
            UnsavedAnswer::Save => self.save(view),
            UnsavedAnswer::Discard => true,
            UnsavedAnswer::Stay => false,
        };
        goes.then_some(departure)
    }

    /// Shows something of a model, and tells whether there is such a model.
    ///
    /// The player first says what becomes of the changes of the one that is open.
    pub fn go_to(&mut self, place: &ModelPlace, view: &ModelEditorView) -> bool {
        let Some(choice) = self.catalogue.named(&place.name) else {
            return false;
        };
        let asset = self.catalogue.asset(choice);
        let is_same = |opened: &&mut OpenedModel| Some(&opened.file.asset) == asset;
        if let Some(opened) = self.opened.as_mut().filter(is_same) {
            self.chooser = None;
            place.keys.into_iter().for_each(|keys| opened.hold(keys));
        } else if self.depart(Departure::Model(choice, place.keys)).is_some() {
            self.open(choice, place.keys, view);
        }
        true
    }

    /// Remembers what a key of the keypad asks the view.
    pub fn press(&mut self, key: ViewKey) {
        self.viewport.press(key);
    }

    /// Whether the keys of the keypad move the view, instead of writing the numbers of a gesture.
    pub const fn takes_keypad(&self) -> bool {
        !self.tools.is_busy() && !self.image.is_busy() && !self.timeline.is_busy()
    }

    /// Leaves what is being done, what is over the view or the geometry of a part, whichever comes first, and tells whether there was nothing to leave.
    pub fn leave(&mut self) -> bool {
        if self.departure.take().is_some() {
            return false;
        }
        if let Some(opened) = self.opened.as_mut().filter(|_| self.chooser.is_none()) {
            if self.tools.cancel(opened) || self.image.cancel(opened) || self.timeline.cancel(opened) {
                return false;
            }
            if opened.is_shaping() {
                opened.session.leave();
                return false;
            }
        }
        // The choice of the first model is the editor itself.
        self.opened.is_none() || self.chooser.take().is_none()
    }

    /// Draws the panels, and follows what the player does.
    pub fn show(&mut self, ui: &Ui, view: &ModelEditorView) -> Option<ModelRequest> {
        let area = ui.available_rect_before_wrap();
        PanelStyle::with(ui.ctx(), || self.show_panels(ui.ctx(), area, view))
    }

    fn show_panels(&mut self, context: &Context, area: Rect, view: &ModelEditorView) -> Option<ModelRequest> {
        let builder = UiBuilder::new().max_rect(area).layer_id(LayerId::background());
        let mut ui = Ui::new(context.clone(), Id::unique("model editor"), builder);
        self.longest_side = ui.input(|input| input.max_texture_side);
        let mut request = None;
        let is_covered = self.chooser.is_some() || self.departure.is_some();
        // What is under a question does not have the keys.
        let events = is_covered.then(|| ui.input_mut(|input| std::mem::take(&mut input.events)));
        if !is_covered && !context.text_edit_focused() {
            // The key that goes to the next field enters the geometry.
            context.memory_mut(|memory| memory.move_focus(FocusDirection::None));
        }
        let mut departure = None;
        if let Some(opened) = &mut self.opened {
            let is_changed = !opened.saving.is_written(opened.session.document());
            let is_edited = is_changed || opened.saving.owner().is_some();
            let bar = Panel::top("tools")
                .exact_size(TOOL_BAR_HEIGHT)
                .resizable(false)
                .frame(PanelStyle::frame())
                .show(&mut ui, |ui| {
                    let bar = ToolBar {
                        texts: view.texts,
                        name: &opened.name,
                        file: &file_identifier(&opened.file.asset),
                        is_shaping: opened.is_shaping(),
                        is_changed,
                        is_edited,
                        notice: self.notice.as_ref(),
                    };
                    bar.show(ui, &mut self.viewport.options)
                });
            match bar.inner {
                Some(ToolBarRequest::Open) => self.chooser = Some(CataloguePanel::default()),
                Some(ToolBarRequest::Save) => {
                    self.save(view);
                }
                Some(ToolBarRequest::Restore) => self.restore(view),
                Some(ToolBarRequest::Ask(question)) => {
                    request = Some(ModelRequest::Ask(ModelQuestion::Opened(question)));
                }
                None => {}
            }
            let opened = self.opened.as_mut()?;
            let work = Panel::top("work")
                .exact_size(WORK_BAR_HEIGHT)
                .resizable(false)
                .frame(PanelStyle::frame().inner_margin(Margin::symmetric(8, 4)))
                .show(&mut ui, |ui| {
                    WorkBar { texts: view.texts }.show(ui, opened, &self.tools)
                });
            let mut asked = work.inner;
            let height = ui.available_height();
            let largest = height * LARGEST_KEYS;
            let movement = if opened.session.state().played().is_some() {
                Panel::bottom("movement")
                    .default_size(KEYS_HEIGHT.min(height * USUAL_KEYS))
                    .size_range(LEAST_KEYS.min(largest)..=largest)
                    .resizable(true)
            } else {
                Panel::bottom("timeline")
                    .exact_size(TIMELINE_HEIGHT)
                    .resizable(false)
            };
            let movement = movement.frame(PanelStyle::frame());
            let movement = movement.show(&mut ui, |ui| self.timeline.show(ui, view.texts, opened));
            asked = asked.or(movement.inner);
            let shows_image = self.viewport.options.shows_image && opened.is_shaping();
            let share = if shows_image { SMALLEST_SIDE } else { LARGEST_SIDE };
            let side = ui.available_width() * share;
            let [narrowest, widest] = SIDE_WIDTHS.map(|width| width.min(side));
            Panel::right("model")
                .default_size(SIDE_WIDTH.min(widest))
                .size_range(narrowest..=widest)
                .frame(PanelStyle::frame())
                .show(&mut ui, |ui| {
                    let height = ui.available_height();
                    let largest = height * LARGEST_PROPERTIES;
                    Panel::bottom("properties")
                        .default_size(PROPERTIES_HEIGHT.min(height * USUAL_PROPERTIES))
                        .size_range(LEAST_PROPERTIES.min(largest)..=largest)
                        .resizable(true)
                        .frame(Frame::new())
                        .show(ui, |ui| {
                            let panel = PropertiesPanel {
                                texts: view.texts,
                                tools: &self.tools,
                            };
                            let question = panel.show(ui, opened);
                            let question = question.map(ModelQuestion::Opened);
                            request = request.take().or(question.map(ModelRequest::Ask));
                        });
                    self.outline.show(ui, view.texts, opened);
                });
            if shows_image {
                let [narrowest, widest] = IMAGE_WIDTHS.map(|width| width.min(side));
                let image = Panel::left("image")
                    .default_size(IMAGE_WIDTH.min(widest))
                    .size_range(narrowest..=widest)
                    .frame(PanelStyle::frame())
                    .show(&mut ui, |ui| self.image.show(ui, view.texts, opened));
                asked = asked.or(image.inner);
            }
            CentralPanel::default().frame(Frame::new()).show(&mut ui, |ui| {
                let rect = ui.available_rect_before_wrap();
                self.viewport.show(ui, view.texts, opened, &mut self.tools);
                OperationPanel { texts: view.texts }.show(ui, rect, opened);
            });
            if let Some((command, seen)) = asked.zip(self.viewport.view()) {
                self.tools.run(command, opened, seen);
            }
            if !is_covered && self.takes_keypad() && !ui.ctx().egui_wants_keyboard_input() {
                if ui.input_mut(|input| input.consume_key(Modifiers::COMMAND, Key::S)) {
                    self.save(view);
                }
                self.take_keys(&ui);
            }
        }
        if let Some(events) = events {
            ui.input_mut(|input| input.events = events);
        }
        if self.departure.is_some() {
            departure = self.ask(&ui, view).or(departure);
        } else if let Some(chooser) = &mut self.chooser {
            let content = CatalogueContent {
                texts: view.texts,
                catalogue: &self.catalogue,
                failure: self.failure.as_deref(),
            };
            let outcome = if self.opened.is_some() {
                chooser.show_over(&ui, content)
            } else {
                chooser.show_alone(&mut ui, content)
            };
            match outcome {
                Some(CatalogueOutcome::Open(choice)) => {
                    departure = self.depart(Departure::Model(choice, None))
                }
                Some(CatalogueOutcome::Import) => {
                    request = Some(ModelRequest::Ask(ModelQuestion::NewModel));
                }
                Some(CatalogueOutcome::Leave) => self.chooser = None,
                None => {}
            }
        }
        if let Some(path) = self.coming.take() {
            departure = self.add_model(&path, view).or(departure);
        }
        match departure {
            Some(Departure::Model(choice, keys)) => self.open(choice, keys, view),
            Some(Departure::Outside) => request = Some(ModelRequest::Close),
            None => {}
        }
        if let Some(opened) = &mut self.opened {
            let is_held = ui.input(|input| input.pointer.any_down()) || context.text_edit_focused();
            if !is_held {
                opened.session.end_change();
            }
            opened.timeline.advance(ui.input(playing_time));
            opened.settle();
        }
        request
    }

    /// Uses the file the player has chosen, or writes there what was asked.
    pub fn answer(&mut self, question: ModelQuestion, path: &Path) {
        let ModelQuestion::Opened(question) = question else {
            self.coming = Some(path.to_owned());
            return;
        };
        let Some(opened) = &mut self.opened else {
            return;
        };
        if let Err(error) = follow_file(question, path, opened, self.longest_side) {
            let error = anyhow::Error::from(error);
            warn!(path = %path.display(), "the file cannot be used: {error:?}");
            opened.notice = Some(Notice::Failed(format!("{error:#}")));
        }
    }

    /// Draws the model, or an empty view until there is one.
    pub fn draw(&self, painter: &mut PicturePainter, encoder: &mut CommandEncoder, target: DrawTarget) {
        match &self.opened {
            Some(opened) => self.viewport.draw(painter, encoder, target, opened),
            None => Viewport::draw_empty(painter, encoder, target),
        }
    }

    fn open(&mut self, choice: CatalogueChoice, keys: Option<HeldKeys>, view: &ModelEditorView) {
        let Some(entry) = self.catalogue.entries.get(choice.entry) else {
            return;
        };
        match OpenedModel::open(view, entry, choice.variant) {
            Ok(mut opened) => {
                self.notice = None;
                if let Some((opened, keys)) = opened.as_mut().zip(keys) {
                    opened.hold(keys);
                }
                self.opened = opened.or(self.opened.take());
                self.chooser = None;
                self.failure = None;
                self.outline = OutlinePanel::default();
                self.tools = WorkTools::default();
                self.image = ImagePanel::default();
            }
            Err(error) => {
                let error = anyhow::Error::from(error);
                warn!(model = entry.name, "the model cannot be opened: {error:?}");
                self.failure = Some(format!("{error:#}"));
            }
        }
    }

    /// Follows the keys that change what is seen.
    fn take_keys(&mut self, ui: &Ui) {
        let Some(opened) = &mut self.opened else {
            return;
        };
        let pressed = |modifiers, key| ui.input_mut(|input| input.consume_key(modifiers, key));
        if pressed(Modifiers::ALT, Key::H) {
            opened.shown.show_all();
        }
        if let Some(node) = opened.selected() {
            if pressed(Modifiers::SHIFT, Key::H) {
                opened.shown.isolate(opened.session.document(), node);
            }
            if pressed(Modifiers::NONE, Key::H) {
                opened.shown.toggle(opened.session.document(), node);
            }
        }
        if opened.session.state().played().is_some() {
            if pressed(Modifiers::NONE, Key::Space) {
                opened.timeline.toggle();
            }
            for (key, step) in [(Key::ArrowLeft, -1.0), (Key::ArrowRight, 1.0)] {
                if pressed(Modifiers::NONE, key) {
                    opened.timeline.go_to(opened.timeline.frame.round() + step);
                }
            }
        }
        let options = &mut self.viewport.options;
        if pressed(Modifiers::NONE, Key::Z) {
            options.shading = match options.shading {
                Shading::Wire => Shading::Rendered,
                Shading::Rendered | Shading::Solid => Shading::Wire,
            };
        }
        let views = [
            (Key::Num1, ViewKey::Front),
            (Key::Num3, ViewKey::Right),
            (Key::Num7, ViewKey::Top),
            (Key::Num9, ViewKey::Opposite),
            (Key::Num5, ViewKey::Flat),
            (Key::Period, ViewKey::Frame),
            (Key::Home, ViewKey::FrameAll),
        ];
        for (key, view) in views {
            if pressed(Modifiers::NONE, key) {
                self.viewport.press(view);
            }
        }
    }
}
