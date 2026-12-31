use capsule_model::scene::{Framing, ScreenPart};
use capsule_modelling::outline::OutlineNode;
use capsule_modelling::view::ViewSpace;
use capsule_render::overlay::OverlayLayer;
use capsule_render::renderer::DrawTarget;
use egui::{Id, Pos2, Rect, Sense, Ui};
use glam::{Vec2, Vec3};
use wgpu::CommandEncoder;

use super::ViewportOptions;
use super::gesture_shapes::gesture_layer;
use super::model_scene::{empty_scene, model_scene};
use super::overlay_shapes::overlay_layers;
use super::view_status::show_status;
use crate::drawing::PicturePainter;
use crate::free_view::{
    FrameRequest, ViewKey, WorkView, camera_view, follow_key, follow_mouse, show_compass,
};
use crate::interface::InterfaceTexts;
use crate::model_editor::opened::OpenedModel;
use crate::model_editor::work::WorkTools;

/// Greatest distance between the mouse and the joint it takes, in points.
const JOINT_REACH: f32 = 9.0;

/// The part of the window that shows the model.
#[derive(Debug, Clone, Default)]
pub struct Viewport {
    /// What it shows.
    pub options: ViewportOptions,
    /// Where it is in the window, once it has been shown.
    part: Option<ScreenPart>,
    /// Width of the window for a height of 1.
    window_aspect_ratio: f32,
    /// What the keys of the keypad have asked since the last picture.
    keys: Vec<ViewKey>,
    /// Where the model was the last time.
    view: Option<WorkView>,
    /// Lines a cut would make.
    pub(super) cut_lines: Vec<[Vec3; 2]>,
    /// What shows how the gesture being done goes.
    pub(super) gesture: Option<OverlayLayer>,
    /// Whether what is behind the faces of the geometry is seen.
    pub(super) sees_through: bool,
}

impl Viewport {
    /// Remembers what a key of the keypad asks.
    pub fn press(&mut self, key: ViewKey) {
        self.keys.push(key);
    }

    /// Follows the mouse and the keys on the space that is left, the tools having them first.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        texts: &InterfaceTexts,
        opened: &mut OpenedModel,
        tools: &mut WorkTools,
    ) {
        let window = ui.ctx().content_rect();
        let rect = ui.available_rect_before_wrap();
        self.window_aspect_ratio = window.aspect_ratio();
        let corner = (rect.min - window.min) / window.size();
        let size = rect.size() / window.size();
        self.part = Some(ScreenPart {
            corner: Vec2::new(corner.x, corner.y),
            size: Vec2::new(size.x, size.y),
        });
        opened.camera.follow_shape(rect.aspect_ratio());
        let response = ui.interact(rect, Id::unique("model view"), Sense::click_and_drag());
        if !tools.is_busy() {
            follow_mouse(ui, &response, &mut opened.camera);
        }
        let is_opposite = ui.input(|input| input.modifiers.command);
        for key in std::mem::take(&mut self.keys) {
            match follow_key(key, is_opposite, &mut opened.camera) {
                Some(FrameRequest::Selection) => opened.frame_selected(rect.aspect_ratio()),
                Some(FrameRequest::Everything) => opened.frame(None, rect.aspect_ratio()),
                None => {}
            }
        }
        let view = WorkView::new(ui, self.space(opened, rect), opened.camera);
        let is_added = ui.input(|input| input.modifiers.shift);
        let position = response.interact_pointer_pos().filter(|_| response.clicked());
        if let Some(position) = position.filter(|_| tools.chooses_objects(opened)) {
            let node = self.node_at(opened, &view.space, position);
            opened.select(node, is_added);
        }
        tools.follow(ui, texts, &response, opened, &view);
        self.cut_lines = tools.cut_lines(opened);
        self.gesture = tools
            .gesture()
            .map(|gesture| gesture_layer(gesture, &opened.camera));
        self.sees_through = tools.sees_through;
        show_compass(ui, rect, &mut opened.camera);
        self.view = Some(view);
        show_status(ui, rect, texts, tools.status(), opened.notice.as_ref());
    }

    /// Draws the model on the part of the window it has.
    pub fn draw(
        &self,
        painter: &mut PicturePainter,
        encoder: &mut CommandEncoder,
        target: DrawTarget,
        opened: &OpenedModel,
    ) {
        let Some(part) = self.part else {
            return;
        };
        let framing = Framing::alone(part, target.size[0] as f32 / target.size[1].max(1) as f32);
        let camera = camera_view(&opened.camera, framing);
        let scene = model_scene(opened, camera, self.options.shading);
        let layers = overlay_layers(opened, self);
        let target = target.within(part).alone(true);
        painter
            .scenes
            .draw_with(&painter.graphics, encoder, target, &scene, &layers);
    }

    /// Draws what is behind a model, on the whole window.
    pub fn draw_empty(painter: &mut PicturePainter, encoder: &mut CommandEncoder, target: DrawTarget) {
        painter
            .scenes
            .draw(&painter.graphics, encoder, target, &empty_scene());
    }

    /// Where the places of the model are on the screen.
    fn space(&self, opened: &OpenedModel, rect: Rect) -> ViewSpace {
        let part = self.part.unwrap_or_default();
        let framing = Framing::alone(part, self.window_aspect_ratio);
        let camera = camera_view(&opened.camera, framing);
        let matrix = camera.lens.projection(framing) * camera.view();
        let [corner, size] = [rect.min.to_vec2(), rect.size()].map(|place| Vec2::new(place.x, place.y));
        ViewSpace::new(matrix, corner, size)
    }

    /// Where the model was on the screen the last time, and where the mouse was.
    pub const fn view(&self) -> Option<&WorkView> {
        self.view.as_ref()
    }

    /// The joint or the surface under the mouse.
    fn node_at(&self, opened: &OpenedModel, space: &ViewSpace, position: Pos2) -> Option<OutlineNode> {
        let position = Vec2::new(position.x, position.y);
        let joint = self
            .options
            .shows_bones
            .then(|| joint_at(opened, space, position))
            .flatten();
        joint.or_else(|| {
            let meshes = &opened.assembly().meshes;
            let ray = space.ray(position);
            let hit = opened
                .places()
                .hit(meshes, &ray, |surface| opened.sees(surface))?;
            Some(OutlineNode::Surface(hit.surface))
        })
    }
}

/// The joint the closest to the mouse, among those of the parts that are seen.
fn joint_at(opened: &OpenedModel, space: &ViewSpace, position: Vec2) -> Option<OutlineNode> {
    let parts = opened.pose().parts.iter().enumerate();
    let parts = parts.filter(|(part, _)| {
        let node = OutlineNode::Part(*part);
        opened.shown.shows_node(opened.document(), node) == Some(true)
    });
    let joints = parts.flat_map(|(part, pose)| {
        let own = opened.document().parts.get(part);
        let is_there = move |joint: usize| {
            let joint = own.and_then(|part| part.joints.get(joint));
            joint.is_some_and(|joint| !joint.is_removed)
        };
        let joints = pose.joints.iter().enumerate();
        joints
            .filter(move |(joint, _)| is_there(*joint))
            .filter_map(move |(joint, place)| {
                let place = space.place(Vec3::from(place.translation))?;
                let distance = place.position.distance(position);
                Some((distance, OutlineNode::Joint { part, joint }))
            })
    });
    joints
        .filter(|(distance, _)| *distance <= JOINT_REACH)
        .min_by(|(first, _), (second, _)| first.total_cmp(second))
        .map(|(_, node)| node)
}
