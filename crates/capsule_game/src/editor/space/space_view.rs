use std::collections::BTreeSet;

use capsule_content::definition::contents::LayerPlace;
use capsule_model::scene::{Framing, ScreenPart};
use capsule_modelling::transform::GestureKind;
use capsule_modelling::view::{OrbitCamera, ViewSpace};
use capsule_render::renderer::DrawTarget;
use egui::{CursorIcon, Id, Key, Modifiers, PointerButton, Pos2, Rect, Response, Sense, Ui};
use glam::{Affine3A, Vec2};
use wgpu::CommandEncoder;

use super::{GestureEnd, Handle, PieceGesture, PieceHandles, TakenPiece};
use crate::drawing::PicturePainter;
use crate::editor::EditDraft;
use crate::editor::pieces::{EditedScreen, PieceValues, SelectedPiece};
use crate::free_view::{
    FrameRequest, ViewKey, ViewText, WorkView, camera_view, floor, follow_key, follow_mouse, gesture_axes,
    show_compass, show_view_text,
};
use crate::interface::InterfaceTexts;
use crate::screen::{MainLayer, ScreenPiece, ScreenView, SpaceScreen, SpaceSight};

/// How far the camera has turned from what the player sees when the view opens, as if the mouse had moved by some
/// points.
const FIRST_TURN: Vec2 = Vec2::new(-52.0, 26.0);
/// Keys that start a gesture.
const GESTURE_KEYS: [(Key, GestureKind); 3] = [
    (Key::G, GestureKind::Move),
    (Key::R, GestureKind::Turn),
    (Key::S, GestureKind::Scale),
];

/// The part of the window that shows the screen from anywhere.
#[derive(Debug, Clone)]
pub struct SpaceView {
    camera: OrbitCamera,
    /// Whether the camera has been put in front of the screen.
    is_placed: bool,
    /// The layer whose world it is, which stays the same whatever comes on the screen.
    pub main: Option<MainLayer>,
    /// The layers the player does not want to see here.
    pub hidden: BTreeSet<LayerPlace>,
    /// The piece all of which is to be seen.
    pub framed: Option<ScreenPiece>,
    /// Where it is in the window, once it has been shown.
    part: Option<ScreenPart>,
    /// Width of the window for a height of 1.
    window_aspect_ratio: f32,
    /// What the keys of the keypad have asked since the last picture.
    keys: Vec<ViewKey>,
    gesture: Option<PieceGesture>,
    sight: Option<SpaceSight>,
}

impl Default for SpaceView {
    fn default() -> Self {
        Self {
            camera: OrbitCamera::default(),
            is_placed: false,
            main: None,
            hidden: BTreeSet::new(),
            framed: None,
            part: None,
            window_aspect_ratio: Framing::ORIGINAL_ASPECT_RATIO,
            keys: Vec::new(),
            gesture: None,
            sight: None,
        }
    }
}

/// What the player works on in the view.
#[derive(Debug)]
pub struct SpaceWork<'a> {
    /// The texts.
    pub texts: &'a InterfaceTexts,
    /// The screen.
    pub screen: EditedScreen<'a>,
    /// Where everything of it is.
    pub world: &'a SpaceScreen,
    /// What has changed.
    pub draft: &'a mut EditDraft,
    /// The piece the player works on.
    pub selected: &'a mut Option<SelectedPiece>,
    /// The layer the player works on, instead of a piece.
    pub layer: &'a mut Option<LayerPlace>,
    /// The one that is shown in the list under the mouse.
    pub pointed: Option<&'a ScreenPiece>,
    /// What the handles do.
    pub tool: GestureKind,
    /// Width and height of what the picture of the player shows, 1 being those of what the original shows.
    pub spread: Vec2,
}

impl SpaceView {
    /// Remembers what a key of the keypad asks.
    pub fn press(&mut self, key: ViewKey) {
        self.keys.push(key);
    }

    /// Goes in front of another screen, which is there from now on.
    pub fn leave_screen(&mut self) {
        *self = Self::default();
    }

    /// Whether a gesture takes the keys and the mouse.
    pub const fn is_busy(&self) -> bool {
        self.gesture.is_some()
    }

    /// Follows the mouse and the keys on the space that is left.
    pub fn show(&mut self, ui: &mut Ui, work: &mut SpaceWork) {
        let window = ui.ctx().content_rect();
        let rect = ui.available_rect_before_wrap();
        self.window_aspect_ratio = window.aspect_ratio();
        let corner = (rect.min - window.min) / window.size();
        let size = rect.size() / window.size();
        self.part = Some(ScreenPart {
            corner: Vec2::new(corner.x, corner.y),
            size: Vec2::new(size.x, size.y),
        });
        self.main.clone_from(&work.world.main);
        self.follow_camera(rect, work.world);
        let response = ui.interact(rect, Id::unique("screen view"), Sense::click_and_drag());
        if self.gesture.is_none() {
            follow_mouse(ui, &response, &mut self.camera);
        }
        self.follow_keys(ui, rect, work);
        let view = WorkView::new(ui, self.space(rect), self.camera);
        if let Some(gesture) = &mut self.gesture {
            let seen = view.gesture(ui.input(|input| input.modifiers.command));
            let end = gesture.follow(ui, &seen, &work.screen, work.draft);
            show_view_text(ui, rect, ViewText::Status(&gesture.text(&seen, work.texts)));
            if let Some(GestureEnd::Done | GestureEnd::Left) = end {
                self.gesture = None;
            }
        } else {
            self.follow_tools(ui, &response, &view, work);
        }
        show_compass(ui, rect, &mut self.camera);
        self.look(rect, work);
    }

    /// Puts the camera in front of the screen the first time, and keeps what it frames whole.
    fn follow_camera(&mut self, rect: Rect, world: &SpaceScreen) {
        if !self.is_placed
            && let Some(layer) = world.main_layer()
            && let Some(bounds) = layer.picture_bounds()
        {
            self.camera.look_along(layer.ahead());
            self.camera.orbit(FIRST_TURN);
            self.camera.frame(&bounds, rect.aspect_ratio());
            self.is_placed = true;
        }
        self.camera.follow_shape(rect.aspect_ratio());
    }

    fn follow_keys(&mut self, ui: &Ui, rect: Rect, work: &SpaceWork) {
        let is_opposite = ui.input(|input| input.modifiers.command);
        let selected = work.selected.as_ref().map(|selected| &selected.piece);
        let mut framed = self.framed.take();
        for key in std::mem::take(&mut self.keys) {
            match follow_key(key, is_opposite, &mut self.camera) {
                Some(FrameRequest::Selection) => framed = selected.cloned(),
                Some(FrameRequest::Everything) => self.frame_all(rect, work.world),
                None => {}
            }
        }
        if !ui.ctx().egui_wants_keyboard_input() {
            let pressed = |key| ui.input_mut(|input| input.consume_key(Modifiers::NONE, key));
            if pressed(Key::Home) {
                self.frame_all(rect, work.world);
            }
            if pressed(Key::F) {
                framed = selected.cloned();
            }
        }
        if let Some((_, piece)) = framed.and_then(|piece| work.world.find(&piece)) {
            self.camera.frame(&piece.bounds(), rect.aspect_ratio());
        }
    }

    /// Shows the whole picture of the player, and the side the camera looks from stays the same.
    fn frame_all(&mut self, rect: Rect, world: &SpaceScreen) {
        let layer = world.main_layer();
        if let Some(bounds) = layer.and_then(|layer| layer.picture_bounds()) {
            self.camera.frame(&bounds, rect.aspect_ratio());
        }
    }

    /// Follows what the mouse and the keys do to the pieces, without any gesture.
    fn follow_tools(&mut self, ui: &Ui, response: &Response, view: &WorkView, work: &mut SpaceWork) {
        let taken = work.selected.as_ref().and_then(|selected| taken(selected, work));
        let handles = taken
            .as_ref()
            .and_then(|taken| PieceHandles::new(work.tool, taken.pivot, taken.axes(work.tool), &view.space));
        let position = response.hover_pos();
        let handle_at = |place: Option<Pos2>| handles.as_ref()?.at(place?);
        let pointed = handle_at(position);
        if let Some(handles) = &handles {
            let painter = ui.painter().with_clip_rect(response.rect);
            handles.paint(&painter, pointed);
        }
        if pointed.is_some() {
            ui.ctx().set_cursor_icon(CursorIcon::Grab);
        }
        let modifiers = ui.input(|input| input.modifiers);
        let starts = response.drag_started_by(PointerButton::Primary) && !modifiers.alt;
        let origin = ui.input(|input| input.pointer.press_origin()).filter(|_| starts);
        let hits = |place: Pos2| {
            let ray = view.space.ray(Vec2::new(place.x, place.y));
            let hits = work.world.hits(&ray, |layer| !self.hidden.contains(&layer.place));
            hits.into_iter()
                .map(|piece| piece.piece.clone())
                .collect::<Vec<_>>()
        };
        let mut gesture = None;
        if let Some((taken, origin)) = taken.as_ref().zip(origin) {
            let handle = handle_at(Some(origin)).or_else(|| {
                let is_hit = hits(origin).contains(&taken.selected.piece);
                is_hit.then_some(Handle::Middle)
            });
            gesture = handle.map(|handle| (work.tool, Some(handle)));
        }
        if !ui.ctx().egui_wants_keyboard_input() {
            let pressed = |key| ui.input_mut(|input| input.consume_key(Modifiers::NONE, key));
            let keys = GESTURE_KEYS.into_iter().filter(|(key, _)| pressed(*key));
            gesture = keys.map(|(_, kind)| (kind, None)).next_back().or(gesture);
        }
        let gesture = gesture.zip(taken.as_ref());
        let gesture = gesture.map(|((kind, handle), taken)| {
            PieceGesture::new(kind, taken, work.draft, view.position(), handle)
        });
        if let Some(place) = response.interact_pointer_pos().filter(|_| response.clicked()) {
            let hits = hits(place);
            let selected = work.selected.as_ref().map(|selected| &selected.piece);
            let known = hits.iter().position(|piece| Some(piece) == selected);
            let next = known.map_or(0, |known| (known + 1) % hits.len());
            let piece = hits.get(next).cloned();
            *work.selected = piece.map(|piece| work.screen.select(work.draft, piece));
        }
        self.gesture = gesture;
    }

    /// Remembers what the next picture shows.
    fn look(&mut self, rect: Rect, work: &SpaceWork) {
        let Some(framing) = self.framing() else {
            return;
        };
        let selected = work.selected.as_ref().map(|selected| &selected.piece);
        let pointed = work.pointed.filter(|pointed| Some(*pointed) != selected);
        let gesture = self.gesture.as_ref();
        self.camera.follow_shape(rect.aspect_ratio());
        self.sight = Some(SpaceSight {
            camera: camera_view(&self.camera, framing),
            main: self.main.clone(),
            hidden: self.hidden.clone(),
            floor: Some(floor(&self.camera)),
            pointed: pointed.cloned(),
            selected: selected.cloned(),
            spread: work.spread,
            overlay: gesture.map(|gesture| gesture_axes(&gesture.gesture, &self.camera)),
        });
    }

    fn framing(&self) -> Option<Framing> {
        Some(Framing::alone(self.part?, self.window_aspect_ratio))
    }

    /// Where the places of the world are on the screen.
    fn space(&self, rect: Rect) -> ViewSpace {
        let framing = self.framing().unwrap_or_default();
        let camera = camera_view(&self.camera, framing);
        let matrix = camera.lens.projection(framing) * camera.view();
        let [corner, size] = [rect.min.to_vec2(), rect.size()].map(|place| Vec2::new(place.x, place.y));
        ViewSpace::new(matrix, corner, size)
    }

    /// Draws the screen on the part of the window it has.
    pub fn draw(
        &self,
        painter: &mut PicturePainter,
        encoder: &mut CommandEncoder,
        target: DrawTarget,
        screen: &ScreenView,
    ) {
        if let Some((part, sight)) = self.part.zip(self.sight.as_ref()) {
            screen.draw_space(painter, encoder, target.within(part).alone(true), sight);
        }
    }
}

impl SpaceWork<'_> {
    /// Shows a piece, or hides it.
    pub fn show_piece(&mut self, piece: &ScreenPiece, is_visible: bool) {
        let root = self
            .world
            .find(piece)
            .map_or(Affine3A::IDENTITY, |(_, piece)| piece.root);
        if let Some(before) = self.screen.values(self.draft, piece, &root) {
            let selected = self.screen.select(self.draft, piece.clone());
            let after = PieceValues { is_visible, ..before };
            self.screen.change(self.draft, &selected, [&before, &after]);
        }
    }
}

/// The selected piece, where it is.
fn taken<'a>(selected: &'a SelectedPiece, work: &SpaceWork<'a>) -> Option<TakenPiece<'a>> {
    let (layer, piece) = work.world.find(&selected.piece)?;
    Some(TakenPiece {
        selected,
        space: layer.space,
        root: piece.root,
        pivot: piece.pivot,
        values: work.screen.values(work.draft, &selected.piece, &piece.root)?,
    })
}
