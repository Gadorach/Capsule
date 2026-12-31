//! What is around the screen when it is seen from anywhere.

use capsule_modelling::transform::GestureKind;
use egui::{CentralPanel, Frame, Id, LayerId, Panel, ScrollArea, Ui, UiBuilder};

use super::MenuEditor;
use crate::editor::space::{ScreenTree, SpaceView, SpaceWork};
use crate::editor::{EditorRequest, EditorView};
use crate::panel_look::{Icon, PanelStyle};
use crate::screen::SeenPiece;

/// Usual width of the list, then the least and the greatest ones.
const TREE_WIDTH: f32 = 220.0;
const TREE_WIDTHS: [f32; 2] = [140.0, 400.0];
/// Usual width of what is told of a piece, then the least and the greatest ones.
const PARTS_WIDTH: f32 = 300.0;
const PARTS_WIDTHS: [f32; 2] = [200.0, 480.0];
/// Largest share of the width of the window that a side has.
const LARGEST_SIDE: f32 = 0.35;
/// Width of the window for a height of 1 under which the sides are under the view.
const NARROW: f32 = 1.0;
/// Share of the height of a narrow window that is under the view, and the largest one.
const UNDER_SHARE: f32 = 0.45;
const LARGEST_UNDER: f32 = 0.7;
/// What the handles can do, with the text of each one.
const TOOLS: [(GestureKind, Icon, &str); 3] = [
    (GestureKind::Move, Icon::Move, "move"),
    (GestureKind::Turn, Icon::Turn, "turn"),
    (GestureKind::Scale, Icon::Resize, "resize"),
];

/// What shows the screen from anywhere.
#[derive(Debug, Clone, Default)]
pub struct SpacePanels {
    pub(super) view: SpaceView,
    tree: ScreenTree,
    /// Whether the player goes back to their own view.
    is_left: bool,
}

impl MenuEditor {
    /// Draws the screen from anywhere with its panels, on the whole window.
    pub(super) fn show_space_panels(
        &mut self,
        ui: &Ui,
        view: &EditorView,
        pieces: &[SeenPiece],
    ) -> Option<EditorRequest> {
        let mut space = self.space.take()?;
        let area = ui.available_rect_before_wrap();
        let builder = UiBuilder::new().max_rect(area).layer_id(LayerId::background());
        let space_ui = Ui::new(ui.ctx().clone(), Id::unique("space editor"), builder);
        let request = PanelStyle::with(ui.ctx(), || self.fill_window(space_ui, view, pieces, &mut space));
        // The player can have asked for their own view.
        if !space.is_left {
            self.space = Some(space);
        }
        request
    }

    fn fill_window(
        &mut self,
        mut ui: Ui,
        view: &EditorView,
        pieces: &[SeenPiece],
        space: &mut SpacePanels,
    ) -> Option<EditorRequest> {
        let area = ui.available_rect_before_wrap();
        let bar = Panel::top("space bar")
            .resizable(false)
            .frame(PanelStyle::frame());
        let mut request = bar.show(&mut ui, |ui| self.show_bar(ui, view, space)).inner;
        if area.aspect_ratio() < NARROW {
            let height = ui.available_height();
            let under = Panel::bottom("space panels")
                .default_size(height * UNDER_SHARE)
                .size_range(0.0..=height * LARGEST_UNDER)
                .frame(PanelStyle::frame());
            let asked = under.show(&mut ui, |ui| {
                ui.columns(2, |columns| {
                    self.show_tree(&mut columns[0], view, space);
                    self.show_properties(&mut columns[1], view, pieces)
                })
            });
            request = asked.inner.or(request);
        } else {
            let side = |sizes: [f32; 2]| sizes.map(|size| size.min(area.width() * LARGEST_SIDE));
            let [narrowest, widest] = side(TREE_WIDTHS);
            let tree = Panel::left("space tree")
                .default_size(TREE_WIDTH.min(widest))
                .size_range(narrowest..=widest)
                .frame(PanelStyle::frame());
            tree.show(&mut ui, |ui| self.show_tree(ui, view, space));
            let [narrowest, widest] = side(PARTS_WIDTHS);
            let parts = Panel::right("space properties")
                .default_size(PARTS_WIDTH.min(widest))
                .size_range(narrowest..=widest)
                .frame(PanelStyle::frame());
            let asked = parts.show(&mut ui, |ui| self.show_properties(ui, view, pieces));
            request = asked.inner.or(request);
        }
        CentralPanel::default().frame(Frame::new()).show(&mut ui, |ui| {
            self.work(view, |work| space.view.show(ui, work));
        });
        request
    }

    /// Lets something work on the screen.
    fn work<T>(&mut self, view: &EditorView, work: impl FnOnce(&mut SpaceWork) -> T) -> Option<T> {
        let before = self.selected.clone();
        let done = work(&mut SpaceWork {
            texts: view.texts,
            screen: view.edited_screen()?,
            world: &self.world,
            draft: &mut self.draft,
            selected: &mut self.selected,
            layer: &mut self.layer,
            pointed: self.pointed.as_ref(),
            spread: view.session.spread(),
        });
        if self.selected.is_some() && self.selected != before {
            self.layer = None;
        }
        Some(done)
    }

    fn show_tree(&mut self, ui: &mut Ui, view: &EditorView, space: &mut SpacePanels) {
        let SpacePanels { view: seen, tree, .. } = space;
        self.pointed = self.work(view, |work| tree.show(ui, seen, work)).flatten();
    }

    fn show_properties(
        &mut self,
        ui: &mut Ui,
        view: &EditorView,
        pieces: &[SeenPiece],
    ) -> Option<EditorRequest> {
        let list = ScrollArea::vertical()
            .auto_shrink(false)
            .id_salt("space properties");
        list.show(ui, |ui| self.show_parts(ui, view, pieces)).inner
    }

    /// Draws what is over the view.
    fn show_bar(&mut self, ui: &mut Ui, view: &EditorView, space: &mut SpacePanels) -> Option<EditorRequest> {
        let texts = view.texts;
        ui.horizontal_wrapped(|ui| {
            let request = self.show_menus(ui, view);
            ui.separator();
            space.is_left = ui.button(texts.interface("player_view")).clicked();
            ui.separator();
            self.show_history(ui, texts);
            ui.separator();
            for (kind, icon, title) in TOOLS {
                let button = icon.choice(ui, space.view.tool == kind);
                if button.on_hover_text(texts.interface(title)).clicked() {
                    space.view.tool = kind;
                }
            }
            request
        })
        .inner
    }
}
