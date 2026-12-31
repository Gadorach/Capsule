use std::sync::Arc;
use std::time::Instant;

use capsule_authoring::bench::BenchChange;
use capsule_content::definition::common::DefinitionId;
use capsule_content::definition::form::{FormNames, FormPreview};
use capsule_content::layer::DefinitionKey;
use capsule_content::library::ContentLibrary;
use capsule_render::renderer::DrawTarget;
use egui::{Frame, Panel, Ui};
use wgpu::CommandEncoder;

use super::{ContentPreview, PreviewFocus, PreviewSubject};
use crate::content_editor::ContentEditorView;
use crate::content_editor::fields::FormAnswer;
use crate::drawing::{PictureOptions, PicturePainter};
use crate::panel_look::{Icon, PanelStyle};

const BAR_HEIGHT: f32 = 34.0;
/// Least width of what is left of the window for the picture to be beside the fields, and not over them.
const WIDE_ENOUGH: f32 = 760.0;
/// Share of this width that the picture has first, and those between which the player can choose.
const WIDTH: f32 = 0.46;
const WIDTHS: [f32; 2] = [0.25, 0.65];
/// Share of the height that the picture has over the fields.
const HEIGHT: f32 = 0.4;

/// What the panel shows.
#[derive(Debug, Clone, Copy)]
pub struct PreviewRequest<'a> {
    /// What shows the definition.
    pub form: &'a FormPreview,
    /// The game with this definition, once it has been put together.
    pub library: Option<&'a Arc<ContentLibrary>>,
    /// The name of the definition.
    pub id: &'a DefinitionId,
}

/// The place where the game shows the definition whose fields are changed.
#[derive(Debug, Default)]
pub struct PreviewPanel {
    preview: ContentPreview,
    focus: PreviewFocus,
    /// Whether the player only wants the fields.
    is_hidden: bool,
    /// Whether the player wants to hear it.
    is_heard: bool,
}

impl PreviewPanel {
    /// Whether the player wants to see it.
    pub const fn is_wanted(&self) -> bool {
        !self.is_hidden
    }

    /// Whether something is being prepared.
    pub const fn is_busy(&self) -> bool {
        self.preview.is_busy()
    }

    /// Shows it, or hides it.
    pub const fn toggle(&mut self) {
        self.is_hidden = !self.is_hidden;
    }

    /// Looks at the first part of a definition, from its beginning.
    pub fn look_at_everything(&mut self) {
        self.focus = PreviewFocus::default();
    }

    /// What the marks of a form stand for.
    pub fn names<'a>(&self, id: &'a DefinitionId, parts: &'a [String]) -> FormNames<'a> {
        FormNames {
            part: self.focus.part(parts),
            item: i64::try_from(self.focus.item(parts)).unwrap_or_default(),
            ..FormNames::of(id)
        }
    }

    /// Goes on until a moment.
    pub fn advance(&mut self, now: Instant) {
        self.preview.advance(now);
        if self.preview.is_over() {
            self.preview.repeat();
        }
    }

    /// Shows the models as they are now, another editor having changed some.
    pub fn follow_models(&mut self) {
        self.preview.renew();
    }

    /// Stops the sounds until it is shown again.
    pub fn rest(&mut self) {
        self.preview.be_quiet();
    }

    /// Where the picture is and how it is made, `resolution` being the one of the game in hundredths.
    pub fn picture(&self, resolution: u32) -> Option<PictureOptions> {
        self.preview.picture(resolution)
    }

    /// Draws the picture, if there is one.
    pub fn draw(
        &self,
        painter: &mut PicturePainter,
        encoder: &mut CommandEncoder,
        target: DrawTarget,
    ) -> bool {
        self.preview.draw(painter, encoder, target)
    }

    /// Looks at what the player asks to see, or at what the player changes in a definition.
    pub fn follow(&mut self, answer: &FormAnswer, key: &DefinitionKey, parts: &[String]) {
        if let Some(place) = &answer.watched {
            self.focus.follow(place, parts);
            self.preview.repeat();
            return;
        }
        let changed = answer.changes.iter().rev().find(|change| change.key() == key);
        if let Some(place) = changed.and_then(BenchChange::place) {
            self.focus.follow(place, parts);
        }
    }

    /// Draws the panel beside the fields, or over them where there is no room.
    pub fn show(&mut self, ui: &mut Ui, view: &ContentEditorView, request: Option<PreviewRequest>) {
        let Some(request) = request.filter(|_| !self.is_hidden) else {
            self.preview.clear();
            return;
        };
        let parts = &request.form.parts;
        self.preview.hear(view.levels.filter(|_| self.is_heard));
        if let Some(library) = request.library {
            let subject = PreviewSubject {
                library: Arc::clone(library),
                screen: request.form.screen.clone(),
                arguments: self.names(request.id, parts).table(&request.form.arguments),
            };
            self.preview.follow(subject, view);
        }
        let size = ui.available_size();
        let panel = if size.x >= WIDE_ENOUGH {
            let [narrowest, widest] = WIDTHS.map(|share| size.x * share);
            Panel::right("preview")
                .default_size(size.x * WIDTH)
                .size_range(narrowest..=widest)
        } else {
            Panel::top("preview over")
                .exact_size(size.y * HEIGHT)
                .resizable(false)
        };
        panel.frame(Frame::NONE).show(ui, |ui| {
            let bar = Panel::top("preview bar")
                .exact_size(BAR_HEIGHT)
                .resizable(false)
                .frame(PanelStyle::frame());
            bar.show(ui, |ui| self.show_parts(ui, view, parts));
            self.preview.show(ui, view);
        });
    }

    /// Lets the player choose what is shown, and see it again.
    fn show_parts(&mut self, ui: &mut Ui, view: &ContentEditorView, parts: &[String]) {
        ui.horizontal_centered(|ui| {
            let again = Icon::Repeat
                .button(ui)
                .on_hover_text(view.texts.interface("again"));
            if again.clicked() {
                self.preview.repeat();
            }
            let sound = if self.is_heard { Icon::Heard } else { Icon::Silent };
            self.is_heard ^= sound
                .button(ui)
                .on_hover_text(view.texts.interface("sound"))
                .clicked();
            let shown = self.focus.part(parts);
            for part in parts.iter().filter(|_| parts.len() > 1) {
                let name = view.texts.field(part).unwrap_or(part);
                if ui.selectable_label(part == shown, name).clicked() {
                    self.focus.choose(part);
                }
            }
        });
    }
}
