use capsule_modelling::mesh::element::EdgeKey;
use capsule_modelling::mesh::selection::{MeshElement, MeshSelection, SelectionMode};
use capsule_modelling::mesh::topology::{EdgeRing, edge_loop};
use capsule_modelling::movement::KeyClipboard;
use capsule_modelling::outline::{NodeSelection, OutlineNode};
use capsule_modelling::session::{GestureEffect, LiveGesture};
use capsule_modelling::sight::SightArea;
use capsule_modelling::skeleton::JointReach;
use capsule_modelling::transform::GestureKind;
use egui::{Key, PointerButton, Response, Ui};
use glam::Vec3;

use super::box_selection::BoxSelection;
use super::command_keys::asked_command;
use super::gesture_text::gesture_text;
use super::loop_cut_aim::LoopCutAim;
use super::{MenuSubject, QuickMenu, WorkMenu};
use crate::free_view::{GestureInput, WorkView};
use crate::interface::InterfaceTexts;
use crate::model_editor::opened::OpenedModel;

/// Greatest distance between the mouse and what it takes, in points.
const REACH: f32 = 20.0;
/// What the distance of what follows is multiplied by for each notch of the wheel.
const REACH_NOTCH: f32 = 1.1;
/// Squares of the floor around what is selected that follow it at first.
const FIRST_REACH: f32 = 2.0;
/// Points the wheel scrolls by at each notch.
const NOTCH: f32 = 50.0;

/// What the player works with: the gesture being done and the choices that stay from one to the next.
#[derive(Debug, Clone, Default)]
pub struct WorkTools {
    /// Whether what is behind faces is taken too.
    pub sees_through: bool,
    /// Whether gestures go by whole steps.
    pub snaps: bool,
    /// Whether what is around the selection follows it.
    pub is_proportional: bool,
    /// What a joint takes with it.
    pub joint_reach: JointReach,
    /// The keys that have been copied.
    pub(super) copied: KeyClipboard,
    /// How far around it is, once the player has used it.
    pub(super) reach: Option<f32>,
    /// What is selected of the geometry.
    pub(super) mode: SelectionMode,
    pub(super) gesture: Option<LiveGesture>,
    pub(super) cut: Option<LoopCutAim>,
    /// A rectangle that starts at the next press of the mouse.
    pub(super) is_boxing: bool,
    area: Option<BoxSelection>,
    pub(super) menu: Option<QuickMenu>,
    /// The values of the gesture, as the player reads them.
    status: Option<String>,
    /// Whether the button of the mouse that has ended a gesture is still held.
    waits_for_release: bool,
}

impl WorkTools {
    /// Whether a gesture follows the mouse and the keys.
    pub const fn is_busy(&self) -> bool {
        self.gesture.is_some() || self.cut.is_some() || self.menu.is_some()
    }

    /// The gesture that is being done.
    pub const fn gesture(&self) -> Option<&LiveGesture> {
        self.gesture.as_ref()
    }

    /// The values of the gesture that is being done, as the player reads them.
    pub fn status(&self) -> Option<&str> {
        self.status.as_deref()
    }

    /// The lines a cut would make where the mouse is.
    pub fn cut_lines(&self, opened: &OpenedModel) -> Vec<[Vec3; 2]> {
        let state = opened.session.state();
        let cut = self.cut.and_then(LoopCutAim::cut);
        let Some((cut, (work, mesh))) = cut.zip(state.mesh()) else {
            return Vec::new();
        };
        let placement = state.placement(work.part);
        let lines = cut.preview(mesh).into_iter();
        lines
            .map(|line| line.map(|end| placement.transform_point3(end)))
            .collect()
    }

    /// Stops what is being done without keeping it, and tells whether something was.
    pub fn cancel(&mut self, opened: &mut OpenedModel) -> bool {
        let was_busy = self.is_busy() || self.is_boxing || self.area.is_some();
        if self.gesture.take().is_some() {
            opened.session.abandon();
        }
        self.cut = None;
        self.menu = None;
        self.is_boxing = false;
        self.area = None;
        was_busy
    }

    /// Follows the mouse and the keys on the view of the model.
    pub fn follow(
        &mut self,
        ui: &Ui,
        texts: &InterfaceTexts,
        response: &Response,
        opened: &mut OpenedModel,
        view: &WorkView,
    ) {
        self.status = None;
        if self.gesture.is_some() {
            self.follow_gesture(ui, texts, opened, view);
            return;
        }
        if self.cut.is_some() {
            self.follow_cut(ui, opened, view);
            return;
        }
        if let Some(menu) = self.menu {
            if let Some(chosen) = menu.show(ui, texts, MenuSubject::of(opened)) {
                self.menu = None;
                self.waits_for_release = true;
                if let Some(command) = chosen {
                    self.run(command, opened, view);
                }
            }
            return;
        }
        if !ui.ctx().egui_wants_keyboard_input()
            && let Some(command) = asked_command(ui, opened.is_shaping())
        {
            self.run(command, opened, view);
        }
        if std::mem::take(&mut self.waits_for_release) {
            self.waits_for_release = ui.input(|input| input.pointer.any_down());
            return;
        }
        self.follow_box(ui, response, opened, view);
        if response.clicked() {
            self.pick(ui, opened, view);
        }
        if response.secondary_clicked() {
            self.menu = Some(QuickMenu {
                menu: WorkMenu::Change,
                place: view.mouse,
            });
        }
    }

    /// Starts a gesture on what is selected.
    pub(super) fn begin(
        &mut self,
        effect: GestureEffect,
        kind: GestureKind,
        opened: &mut OpenedModel,
        view: &WorkView,
    ) {
        opened.session.confirm();
        opened.hold_movement();
        let gesture = LiveGesture::new(opened.session.state(), effect, kind, view.position());
        let Some(mut gesture) = gesture else {
            opened.refuse_nothing();
            return;
        };
        gesture.joint_reach = self.joint_reach;
        let can_reach = effect == GestureEffect::Transform && opened.is_shaping();
        if self.is_proportional && can_reach {
            let reach = self.reach.unwrap_or_else(|| view.camera.square() * FIRST_REACH);
            self.reach = Some(reach);
            gesture.reach = Some(reach);
        }
        let started = opened.session.start(gesture.operation(&view.gesture(false)));
        if opened.follow_result(started) {
            self.gesture = Some(gesture);
        }
    }

    fn follow_gesture(&mut self, ui: &Ui, texts: &InterfaceTexts, opened: &mut OpenedModel, view: &WorkView) {
        let Some(gesture) = &mut self.gesture else {
            return;
        };
        let modifiers = ui.input(|input| input.modifiers);
        let input = GestureInput::take(ui, &mut gesture.gesture.number);
        input
            .constraints
            .iter()
            .for_each(|constraint| gesture.constrain(*constraint));
        if input.has_scrolled {
            let notches = ui.input(|input| input.smooth_scroll_delta().y) / NOTCH;
            if let Some(reach) = &mut gesture.reach {
                *reach *= REACH_NOTCH.powf(notches);
                self.reach = Some(*reach);
            }
        }
        if input.is_left {
            self.gesture = None;
            opened.session.abandon();
        } else {
            let view = view.gesture(self.snaps != modifiers.command);
            gesture.gesture.follow(&view, modifiers.shift);
            let adjusted = opened.session.adjust(gesture.operation(&view));
            opened.follow_result(adjusted);
            self.status = Some(gesture_text(gesture, &view, texts));
            if input.is_done {
                self.gesture = None;
                opened.session.confirm();
            }
        }
        self.waits_for_release = input.is_done || input.is_left;
    }

    /// Looks for the ring of faces under the mouse, until the player cuts it.
    fn follow_cut(&mut self, ui: &Ui, opened: &mut OpenedModel, view: &WorkView) {
        let Some(aim) = &mut self.cut else {
            return;
        };
        let area = SightArea {
            centre: view.position(),
            reach: f32::INFINITY,
        };
        let edge = opened
            .sight()
            .nearest(SelectionMode::Edges, &view.space, &area, self.sees_through);
        aim.edge = match edge {
            Some(MeshElement::Edge(edge)) => Some(edge),
            _ => None,
        };
        let (scrolled, is_done, is_left) = ui.input(|input| {
            (
                input.smooth_scroll_delta().y,
                input.pointer.primary_pressed() || input.key_pressed(Key::Enter),
                input.pointer.secondary_pressed() || input.key_pressed(Key::Escape),
            )
        });
        if scrolled != 0.0 {
            aim.add(scrolled.signum() as i32);
        }
        let cut = aim.cut();
        if is_left {
            self.cut = None;
            self.waits_for_release = true;
        } else if is_done && let Some(cut) = cut {
            self.cut = None;
            self.begin(GestureEffect::Slide(cut), GestureKind::Move, opened, view);
            self.waits_for_release = self.gesture.is_none();
        }
    }

    /// Draws the rectangle, and selects what is inside it once the button of the mouse is let go.
    fn follow_box(&mut self, ui: &Ui, response: &Response, opened: &mut OpenedModel, view: &WorkView) {
        let modifiers = ui.input(|input| input.modifiers);
        if response.drag_started_by(PointerButton::Primary) && (self.is_boxing || !modifiers.alt) {
            let start = ui.input(|input| input.pointer.press_origin());
            self.area = start.map(|start| BoxSelection { start });
        }
        let Some(area) = self.area else {
            return;
        };
        area.draw(ui, view.mouse);
        if ui.input(|input| input.pointer.primary_down()) {
            return;
        }
        self.area = None;
        self.is_boxing = false;
        let corners = area.area(view.mouse);
        if opened.is_shaping() {
            let elements = opened
                .sight()
                .inside(self.mode, &view.space, corners, self.sees_through);
            opened.session.select(|mesh, selection| {
                let mut selection = if modifiers.shift || modifiers.command {
                    selection.clone()
                } else {
                    MeshSelection::none(selection.mode())
                };
                selection.change(mesh, elements, !modifiers.command);
                selection
            });
            return;
        }
        let is_inside = |place: &Vec3| {
            let position = view.space.place(*place).map(|place| place.position);
            position
                .is_some_and(|position| position.cmpge(corners[0]).all() && position.cmple(corners[1]).all())
        };
        let surfaces = opened.places().places.iter().enumerate();
        let surfaces =
            surfaces.filter(|(surface, places)| opened.sees(*surface) && places.iter().any(is_inside));
        let found: Vec<_> = surfaces
            .map(|(surface, _)| OutlineNode::Surface(surface))
            .collect();
        let nodes = &opened.session.state().nodes;
        let kept = nodes
            .iter()
            .filter(|node| modifiers.shift || (modifiers.command && !found.contains(node)));
        let mut chosen = NodeSelection::default();
        kept.for_each(|node| chosen.add(node));
        if !modifiers.command {
            found.into_iter().for_each(|node| chosen.add(node));
        }
        opened.session.choose(chosen);
    }

    /// Selects what is under the mouse.
    fn pick(&self, ui: &Ui, opened: &mut OpenedModel, view: &WorkView) {
        let modifiers = ui.input(|input| input.modifiers);
        if !opened.is_shaping() {
            return;
        }
        let area = SightArea {
            centre: view.position(),
            reach: REACH,
        };
        let sight = opened.sight();
        let found = |mode| sight.nearest(mode, &view.space, &area, self.sees_through);
        if modifiers.alt {
            let Some(MeshElement::Edge(edge)) = found(SelectionMode::Edges) else {
                return;
            };
            opened.session.select(|mesh, selection| {
                let mut chosen = if modifiers.shift {
                    selection.clone()
                } else {
                    MeshSelection::none(selection.mode())
                };
                let line = loop_elements(mesh, edge, selection.mode(), modifiers.command);
                chosen.change(mesh, line, true);
                chosen
            });
            return;
        }
        let element = found(self.mode);
        opened.session.select(|mesh, selection| {
            if modifiers.shift {
                let mut chosen = selection.clone();
                if let Some(element) = element {
                    chosen.change(mesh, [element], !selection.has(element));
                }
                return chosen;
            }
            let mut chosen = MeshSelection::none(selection.mode());
            chosen.change(mesh, element, true);
            chosen
        });
    }

    /// Whether a click on the view chooses a whole object.
    pub fn chooses_objects(&self, opened: &OpenedModel) -> bool {
        !opened.is_shaping() && !self.is_busy() && !self.waits_for_release
    }
}

/// What a line of edges, or a ring of faces, selects in a mode.
fn loop_elements(
    mesh: &capsule_modelling::mesh::EditMesh,
    edge: EdgeKey,
    mode: SelectionMode,
    is_ring: bool,
) -> Vec<MeshElement> {
    if mode == SelectionMode::Faces {
        let ring = EdgeRing::new(mesh, edge);
        return ring.faces.into_iter().map(MeshElement::Face).collect();
    }
    let edges: Vec<_> = if is_ring {
        let ring = EdgeRing::new(mesh, edge).edges.into_iter();
        ring.map(|[first, second]| EdgeKey::new(first, second)).collect()
    } else {
        edge_loop(mesh, edge).into_iter().collect()
    };
    match mode {
        SelectionMode::Vertices => edges
            .into_iter()
            .flat_map(EdgeKey::ends)
            .map(MeshElement::Vertex)
            .collect(),
        SelectionMode::Edges | SelectionMode::Faces => edges.into_iter().map(MeshElement::Edge).collect(),
    }
}
