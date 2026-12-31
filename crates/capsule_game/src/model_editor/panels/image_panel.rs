use std::collections::BTreeSet;

use capsule_model::material::{TextureCoordinates, TextureLayer};
use capsule_model::polygon::face_triangles;
use capsule_modelling::mesh::EditMesh;
use capsule_modelling::mesh::element::FaceKey;
use capsule_modelling::session::{EditOperation, MeshWork};
use capsule_modelling::transform::{GestureKind, ImageGesture};
use egui::epaint::Vertex;
use egui::{
    Color32, Event, Key, Mesh, PointerButton, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui,
};
use glam::{Affine2, Vec2};

use crate::interface::InterfaceTexts;
use crate::model_editor::opened::OpenedModel;
use crate::model_editor::work::{MenuSubject, WorkCommand, WorkMenu, show_entries};

/// Points across the image when the panel opens, as a share of the width of the panel.
const FIRST_SHARE: f32 = 0.85;
/// What the size of the image is multiplied by for each notch of the wheel.
const NOTCH_ZOOM: f32 = 1.15;
const NOTCH: f32 = 50.0;
/// Points across the image, at least and at most.
const SCALES: [f32; 2] = [20.0, 20_000.0];
/// Greatest distance between the mouse and the corner it takes, in points.
const REACH: f32 = 12.0;
/// Largest difference between two places of the image that are the same one.
const SAME: f32 = 1.0e-4;
const CORNER_SIZE: f32 = 2.5;
/// How far from its middle a line fades away, in points.
const LINE_REACH: f32 = 1.0;
const BEHIND: Color32 = Color32::from_rgb(30, 31, 35);
const BORDER: Color32 = Color32::from_rgb(120, 124, 136);
const EDGE: Color32 = Color32::from_rgb(240, 240, 246);
const FACE: Color32 = Color32::from_rgba_premultiplied(60, 36, 10, 60);
const CORNER: Color32 = Color32::from_rgb(20, 20, 26);
const SELECTED: Color32 = Color32::from_rgb(255, 154, 40);
const GESTURES: [(Key, GestureKind); 3] = [
    (Key::G, GestureKind::Move),
    (Key::R, GestureKind::Turn),
    (Key::S, GestureKind::Scale),
];

/// The image of the faces that are selected, with these faces on it.
#[derive(Debug, Clone, Default)]
pub struct ImagePanel {
    /// Where its middle is on the image, and how many points the image is wide, once it has been shown.
    place: Option<(Vec2, f32)>,
    gesture: Option<ImageGesture>,
    /// Where the rectangle that selects corners starts.
    area: Option<Pos2>,
    /// Whether the button of the mouse that has ended a gesture is still held.
    waits_for_release: bool,
}

/// Goes from the image to the screen.
#[derive(Debug, Clone, Copy)]
struct ImageView {
    rect: Rect,
    centre: Vec2,
    scale: f32,
}

impl ImagePanel {
    /// Whether a gesture follows the mouse.
    pub const fn is_busy(&self) -> bool {
        self.gesture.is_some()
    }

    /// Stops the gesture without keeping it, and tells whether there was one.
    pub fn cancel(&mut self, opened: &mut OpenedModel) -> bool {
        self.area = None;
        let was_busy = self.gesture.take().is_some();
        if was_busy {
            opened.session.abandon();
        }
        was_busy
    }

    /// Draws the image and the faces, follows the mouse and the keys over them, and tells what the player asks for.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        texts: &InterfaceTexts,
        opened: &mut OpenedModel,
    ) -> Option<WorkCommand> {
        let title = texts.interface("project");
        let subject = MenuSubject::of(opened);
        let chosen = ui.menu_button(title, |ui| show_entries(ui, texts, WorkMenu::Image, subject));
        let rect = ui.available_rect_before_wrap();
        let response = ui.allocate_rect(rect, Sense::click_and_drag());
        let (centre, scale) = *self
            .place
            .get_or_insert((Vec2::splat(0.5), rect.width() * FIRST_SHARE));
        let mut view = ImageView { rect, centre, scale };
        self.move_view(ui, &response, &mut view);
        self.draw_image(ui, &view, opened);
        self.follow(ui, &response, &view, opened);
        draw_faces(ui, &view, opened);
        if let Some(start) = self.area {
            let end = ui.input(|input| input.pointer.latest_pos()).unwrap_or(start);
            let line = Stroke::new(1.0, EDGE);
            ui.painter()
                .rect_stroke(Rect::from_two_pos(start, end), 0.0, line, StrokeKind::Inside);
        }
        chosen.inner.flatten()
    }

    /// Moves and resizes the image as the mouse does.
    fn move_view(&mut self, ui: &Ui, response: &Response, view: &mut ImageView) {
        if response.dragged_by(PointerButton::Middle) {
            let moved = response.drag_delta();
            view.centre -= Vec2::new(moved.x, moved.y) / view.scale;
        }
        let mouse = ui.input(|input| input.pointer.latest_pos());
        if let Some(mouse) = mouse.filter(|_| response.contains_pointer()) {
            let notches = ui.input(|input| input.smooth_scroll_delta().y) / NOTCH;
            let under = view.on_image(mouse);
            view.scale = (view.scale * NOTCH_ZOOM.powf(notches)).clamp(SCALES[0], SCALES[1]);
            // What is under the mouse stays there.
            view.centre += under - view.on_image(mouse);
        }
        self.place = Some((view.centre, view.scale));
    }

    /// Draws the image as the faces show it, repeated as it is on them.
    fn draw_image(&self, ui: &Ui, view: &ImageView, opened: &mut OpenedModel) {
        let painter = ui.painter_at(view.rect);
        painter.rect_filled(view.rect, 0.0, BEHIND);
        if let Some(layer) = shown_layer(opened) {
            let texture = opened.document().textures.get(layer.texture).cloned();
            if let Some(texture) = texture {
                let handle = opened
                    .textures
                    .get_wrapped(ui.ctx(), layer.texture, &texture, layer.wrap[0]);
                painter.add(Shape::mesh(image_mesh(view, layer.placement, handle.id())));
            }
        }
        let corners = [Vec2::ZERO, Vec2::ONE].map(|corner| view.on_screen(corner));
        let border = Rect::from_two_pos(corners[0], corners[1]);
        painter.rect_stroke(border, 0.0, Stroke::new(1.0, BORDER), StrokeKind::Middle);
    }

    fn follow(&mut self, ui: &Ui, response: &Response, view: &ImageView, opened: &mut OpenedModel) {
        let Some(mouse) = ui.input(|input| input.pointer.latest_pos()) else {
            return;
        };
        if self.gesture.is_some() {
            self.follow_gesture(ui, view.on_image(mouse), opened);
            return;
        }
        if std::mem::take(&mut self.waits_for_release) {
            self.waits_for_release = ui.input(|input| input.pointer.any_down());
            return;
        }
        if response.contains_pointer() && !ui.ctx().egui_wants_keyboard_input() {
            let kind = GESTURES
                .into_iter()
                .find(|(key, _)| ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, *key)));
            if let Some((_, kind)) = kind {
                self.begin(kind, view.on_image(mouse), opened);
                return;
            }
            if ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, Key::A)) {
                opened.session.select_image(|_, work| work.image.clear());
            }
        }
        if response.drag_started_by(PointerButton::Primary) {
            self.area = ui.input(|input| input.pointer.press_origin());
        }
        let is_added = ui.input(|input| input.modifiers.shift);
        if let Some(start) = self.area
            && !ui.input(|input| input.pointer.primary_down())
        {
            self.area = None;
            let area = Rect::from_two_pos(start, mouse);
            let is_inside = |place: Vec2| area.contains(view.on_screen(place));
            opened
                .session
                .select_image(|mesh, work| select(mesh, work, is_added, is_inside));
        } else if response.clicked() {
            let nearest = opened.session.state().mesh().and_then(|(work, mesh)| {
                let corners = places(work, mesh).into_iter().map(|(_, place)| place);
                let distance = |place: &Vec2| view.on_screen(*place).distance(mouse);
                let near = corners.filter(|place| distance(place) <= REACH);
                near.min_by(|first, second| distance(first).total_cmp(&distance(second)))
            });
            opened.session.select_image(|mesh, work| {
                select(mesh, work, is_added, |place| {
                    nearest.is_some_and(|nearest| place.abs_diff_eq(nearest, SAME))
                });
            });
        }
    }

    fn begin(&mut self, kind: GestureKind, mouse: Vec2, opened: &mut OpenedModel) {
        opened.session.confirm();
        let Some((work, mesh)) = opened.session.state().mesh() else {
            return;
        };
        let corners = work.corners(mesh);
        let places = corners.iter().filter_map(|corner| place(mesh, *corner));
        let (sum, count) = places.fold((Vec2::ZERO, 0_u32), |(sum, count), place| {
            (sum + place, count + 1)
        });
        if count == 0 {
            opened.refuse_nothing();
            return;
        }
        let gesture = ImageGesture::new(kind, sum / count as f32, mouse);
        let started = opened
            .session
            .start(EditOperation::MoveImage(gesture.moved(mouse)));
        if opened.follow_result(started) {
            self.gesture = Some(gesture);
        }
    }

    fn follow_gesture(&mut self, ui: &Ui, mouse: Vec2, opened: &mut OpenedModel) {
        let Some(gesture) = &mut self.gesture else {
            return;
        };
        let (mut is_done, mut is_left) = (false, false);
        for event in ui.input_mut(|input| std::mem::take(&mut input.events)) {
            match event {
                Event::Text(text) => {
                    for letter in text.chars() {
                        gesture.number.write(letter);
                    }
                }
                Event::Key {
                    key, pressed: true, ..
                } => match key {
                    Key::Enter | Key::Space => is_done = true,
                    Key::Escape => is_left = true,
                    Key::Backspace => _ = gesture.number.erase(),
                    Key::X => gesture.constrain(0),
                    Key::Y => gesture.constrain(1),
                    _ => {}
                },
                Event::PointerButton {
                    button,
                    pressed: true,
                    ..
                } => match button {
                    PointerButton::Primary => is_done = true,
                    PointerButton::Secondary => is_left = true,
                    _ => {}
                },
                _ => {}
            }
        }
        if is_left {
            opened.session.abandon();
        } else {
            let adjusted = opened
                .session
                .adjust(EditOperation::MoveImage(gesture.moved(mouse)));
            opened.follow_result(adjusted);
            if is_done {
                opened.session.confirm();
            }
        }
        if is_done || is_left {
            self.gesture = None;
            self.waits_for_release = true;
        }
    }
}

impl ImageView {
    fn on_screen(&self, place: Vec2) -> Pos2 {
        let step = (place - self.centre) * self.scale;
        self.rect.center() + egui::vec2(step.x, step.y)
    }

    fn on_image(&self, position: Pos2) -> Vec2 {
        let step = position - self.rect.center();
        self.centre + Vec2::new(step.x, step.y) / self.scale
    }
}

/// The first image of the surface of the faces that are selected, as it is laid on it.
fn shown_layer(opened: &OpenedModel) -> Option<TextureLayer> {
    let (work, mesh) = opened.session.state().mesh()?;
    let face = work.selection.faces.last().and_then(|face| mesh.faces.get(*face));
    let surface = face.map_or_else(|| opened.surface_for_faces(), |face| face.surface);
    let document = opened.document();
    let material = document.materials.get(document.surfaces.get(surface)?.material)?;
    let layers = material.material.layers.iter();
    let mut layers = layers.filter(|layer| layer.coordinates == TextureCoordinates::Surface);
    layers.next().cloned()
}

/// The part of the image a view shows, `placement` going from the places of the corners to those of the image.
fn image_mesh(view: &ImageView, placement: Affine2, texture: egui::TextureId) -> Mesh {
    let rect = view.rect;
    let corners = [
        rect.left_top(),
        rect.right_top(),
        rect.right_bottom(),
        rect.left_bottom(),
    ];
    let vertices = corners.map(|corner| {
        let place = placement.transform_point2(view.on_image(corner));
        Vertex {
            pos: corner,
            uv: egui::pos2(place.x, place.y),
            color: Color32::WHITE,
        }
    });
    Mesh {
        indices: vec![0, 1, 2, 0, 2, 3],
        vertices: vertices.into(),
        texture_id: texture,
    }
}

/// Draws the faces that are selected on the image.
fn draw_faces(ui: &Ui, view: &ImageView, opened: &OpenedModel) {
    let Some((work, mesh)) = opened.session.state().mesh() else {
        return;
    };
    let painter = ui.painter_at(view.rect);
    let chosen = work.corners(mesh);
    // A single shape for all of them, which can be thousands.
    let (mut fills, mut lines) = (Mesh::default(), Mesh::default());
    for key in &work.selection.faces {
        let Some(face) = mesh.faces.get(*key) else {
            continue;
        };
        let corners = face.corners.iter();
        let corners: Vec<_> = corners.map(|corner| view.on_screen(corner.coordinates)).collect();
        if !Rect::from_points(&corners).intersects(view.rect) {
            continue;
        }
        for triangle in face_triangles(&mesh.polygon(*key)) {
            let first = fills.vertices.len() as u32;
            for corner in triangle {
                fills.colored_vertex(corners[corner], FACE);
            }
            fills.add_triangle(first, first + 1, first + 2);
        }
        let next = corners.iter().cycle().skip(1);
        for (start, end) in corners.iter().zip(next) {
            add_line(&mut lines, [*start, *end]);
        }
    }
    painter.add(Shape::mesh(fills));
    painter.add(Shape::mesh(lines));
    for (corner, place) in places(work, mesh) {
        let position = view.on_screen(place);
        if view.rect.contains(position) {
            let is_chosen = chosen.contains(&corner);
            painter.circle_filled(position, CORNER_SIZE, if is_chosen { SELECTED } else { CORNER });
        }
    }
}

/// Adds a line that fades away on both of its sides.
fn add_line(mesh: &mut Mesh, ends: [Pos2; 2]) {
    let side = (ends[1] - ends[0]).normalized().rot90() * LINE_REACH;
    let first = mesh.vertices.len() as u32;
    for end in ends {
        mesh.colored_vertex(end - side, Color32::TRANSPARENT);
        mesh.colored_vertex(end, EDGE);
        mesh.colored_vertex(end + side, Color32::TRANSPARENT);
    }
    for half in [first, first + 1] {
        mesh.add_triangle(half, half + 1, half + 3);
        mesh.add_triangle(half + 1, half + 4, half + 3);
    }
}

/// Where a corner is on the image.
fn place(mesh: &EditMesh, (face, corner): (FaceKey, usize)) -> Option<Vec2> {
    let corner = mesh.faces.get(face)?.corners.get(corner)?;
    Some(corner.coordinates)
}

/// The corners of the faces that are selected, with their places on the image.
fn places(work: &MeshWork, mesh: &EditMesh) -> Vec<((FaceKey, usize), Vec2)> {
    let faces = work.selection.faces.iter();
    let corners = faces.flat_map(|face| {
        let count = mesh.faces.get(*face).map_or(0, |face| face.corners.len());
        (0..count).map(|corner| (*face, corner))
    });
    corners
        .filter_map(|corner| Some((corner, place(mesh, corner)?)))
        .collect()
}

/// Selects the corners whose places are wanted, with those that already were when `is_added` tells it.
fn select(mesh: &EditMesh, work: &mut MeshWork, is_added: bool, is_wanted: impl Fn(Vec2) -> bool) {
    let found = places(work, mesh)
        .into_iter()
        .filter(|(_, place)| is_wanted(*place));
    let found: BTreeSet<_> = found.map(|(corner, _)| corner).collect();
    if is_added {
        work.image.extend(found);
    } else {
        work.image = found;
    }
}
