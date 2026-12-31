use capsule_modelling::movement::KeyEdit;
use capsule_modelling::operation::building::ExtrudeKind;
use capsule_modelling::operation::dressing::ProjectionKind;
use capsule_modelling::operation::removing::MergeKind;
use capsule_modelling::operation::{MeshOperation, MoveVertices};
use capsule_modelling::session::EditOperation;
use capsule_modelling::skeleton::JointReach;
use capsule_modelling::transform::{GestureKind, TransformStep};
use egui::{Align2, Area, Checkbox, DragValue, Frame, Grid, Id, Order, Rect, RichText, Ui, vec2};
use glam::{Quat, Vec3};

use crate::interface::InterfaceTexts;
use crate::model_editor::opened::OpenedModel;
use crate::panel_look::PanelStyle;

/// Space between the panel and the corner of the view.
const MARGIN: f32 = 10.0;
/// Most times something is cut at once.
const MOST_CUTS: u32 = 64;
/// Most sides of a round shape.
const MOST_SIDES: u32 = 128;
const MOST_ROUNDS: u32 = 100;
const HALF_TURN: f32 = 180.0;
/// Change of a length for each point the mouse moves by, as a share of what the camera sees.
const LENGTH_SPEED: f32 = 0.002;
const SHARE_SPEED: f32 = 0.01;
/// Degrees for each point the mouse moves by.
const ANGLE_SPEED: f32 = 1.0;
/// Share of the speed of the other lengths a length that is small beside the model has.
const SMALL_LENGTH: f32 = 0.1;
const FIELD_WIDTH: f32 = 70.0;
/// Frames for each point the mouse moves by.
const FRAME_SPEED: f32 = 0.2;

/// The values of the last thing done, which can still be changed.
#[derive(Debug, Clone, Copy)]
pub struct OperationPanel<'a> {
    /// The texts.
    pub texts: &'a InterfaceTexts,
}

impl OperationPanel<'_> {
    /// Draws the values in the corner of the view, and does the last thing again when one changes.
    pub fn show(&self, ui: &Ui, view: Rect, opened: &mut OpenedModel) {
        let Some(last) = opened
            .session
            .last()
            .copied()
            .filter(|_| !opened.session.is_open())
        else {
            return;
        };
        let mut changed = last;
        let mut fields = OperationFields {
            texts: self.texts,
            speed: opened.camera.place().height * LENGTH_SPEED,
            count: 0,
        };
        let place = view.left_bottom() + vec2(MARGIN, -MARGIN);
        let area = Area::new(Id::unique("last operation"))
            .order(Order::Middle)
            .pivot(Align2::LEFT_BOTTOM);
        area.fixed_pos(place).show(ui.ctx(), |ui| {
            let frame: Frame = PanelStyle::frame();
            frame.corner_radius(6.0).show(ui, |ui| {
                ui.label(RichText::new(self.texts.interface(operation_title(&last))).strong());
                Grid::new("operation")
                    .num_columns(2)
                    .show(ui, |ui| fields.show(ui, &mut changed));
            });
        });
        if changed != last {
            let adjusted = opened.session.adjust(changed);
            opened.follow_result(adjusted);
        }
    }
}

/// The lines of the panel.
struct OperationFields<'a> {
    texts: &'a InterfaceTexts,
    /// Change of a length for each point the mouse moves by.
    speed: f32,
    /// How many lines there are.
    count: usize,
}

impl OperationFields<'_> {
    fn show(&mut self, ui: &mut Ui, operation: &mut EditOperation) {
        match operation {
            EditOperation::Geometry(operation) => self.show_geometry(ui, operation),
            EditOperation::DuplicateSurfaces(moved) => self.show_move(ui, moved),
            EditOperation::AddSurface { shape, .. } => {
                self.show_shape(ui, shape);
            }
            EditOperation::MoveImage(moved) => {
                self.pair(ui, "position", &mut moved.step.x, &mut moved.step.y);
                if let Some(angle) = self.turn(ui, moved.turn) {
                    moved.turn = angle;
                }
                self.pair(ui, "size", &mut moved.scale.x, &mut moved.scale.y);
            }
            EditOperation::MoveJoints { kind, step, reach } => {
                self.show_step(ui, *kind, step);
                let mut is_alone = *reach == JointReach::Alone;
                self.flag(ui, "joint_alone", &mut is_alone);
                *reach = if is_alone {
                    JointReach::Alone
                } else {
                    JointReach::Branch
                };
            }
            EditOperation::PoseJoints { kind, step, .. } => self.show_step(ui, *kind, step),
            EditOperation::EditKeys(KeyEdit::Move { frames, stretch, .. }) => {
                self.number(ui, "frames", frames, FRAME_SPEED);
                self.number(ui, "stretch", stretch, SHARE_SPEED);
            }
            EditOperation::Assign { .. }
            | EditOperation::Separate(_)
            | EditOperation::Attach { .. }
            | EditOperation::JoinSurfaces
            | EditOperation::DeleteSurfaces
            | EditOperation::PlaceJoint { .. }
            | EditOperation::AddJoint { .. }
            | EditOperation::SetParent { .. }
            | EditOperation::RemoveJoints
            | EditOperation::PoseJoint { .. }
            | EditOperation::InsertKeys { .. }
            | EditOperation::SetNumbers { .. }
            | EditOperation::SetKeys(_)
            | EditOperation::EditKeys(_) => {}
        }
    }

    fn show_geometry(&mut self, ui: &mut Ui, operation: &mut MeshOperation) {
        match operation {
            MeshOperation::Move(moved) | MeshOperation::Duplicate(_, moved) => self.show_move(ui, moved),
            MeshOperation::Extrude(extrude, moved) => {
                let mut is_each_face = extrude.kind == ExtrudeKind::EachFace;
                self.flag(ui, "each_face", &mut is_each_face);
                extrude.kind = if is_each_face {
                    ExtrudeKind::EachFace
                } else {
                    ExtrudeKind::Region
                };
                self.show_move(ui, moved);
            }
            MeshOperation::Inset(inset) => {
                self.number(ui, "thickness", &mut inset.thickness, self.speed);
                self.number(ui, "depth", &mut inset.depth, self.speed);
                self.flag(ui, "each_face", &mut inset.is_each_face);
            }
            MeshOperation::Subdivide(subdivide) => self.count(ui, "cuts", &mut subdivide.cuts, 1..=MOST_CUTS),
            MeshOperation::CutLoop(cut) => {
                self.count(ui, "cuts", &mut cut.cuts, 1..=MOST_CUTS);
                self.number(ui, "slide", &mut cut.slide, SHARE_SPEED);
                cut.slide = cut.slide.clamp(-1.0, 1.0);
            }
            MeshOperation::Merge(merge) => {
                if let MergeKind::Distance(distance) = &mut merge.kind {
                    self.number(ui, "distance", distance, self.speed * SMALL_LENGTH);
                    *distance = distance.max(0.0);
                }
            }
            MeshOperation::JoinTriangles(join) => self.angle(ui, &mut join.angle),
            MeshOperation::Shade(shade) => self.angle(ui, &mut shade.angle),
            MeshOperation::Recalculate(recalculate) => {
                self.flag(ui, "face_inside", &mut recalculate.is_inside);
            }
            MeshOperation::AddShape(shape) => self.show_shape(ui, shape),
            MeshOperation::ProjectImage(project) => {
                if let ProjectionKind::Pieces(angle) = &mut project.kind {
                    self.angle(ui, angle);
                }
            }
            MeshOperation::AssignWeight(assign) => {
                self.number(ui, "weight", &mut assign.weight, SHARE_SPEED);
                assign.weight = assign.weight.clamp(0.0, 1.0);
            }
            MeshOperation::SmoothWeights(smooth) => {
                self.count(ui, "rounds", &mut smooth.rounds, 1..=MOST_ROUNDS)
            }
            MeshOperation::Fill(_)
            | MeshOperation::Bridge(_)
            | MeshOperation::Delete(_)
            | MeshOperation::Dissolve(_)
            | MeshOperation::Triangulate(_)
            | MeshOperation::Flip(_) => {}
        }
    }

    /// The values of a gesture.
    fn show_move(&mut self, ui: &mut Ui, moved: &mut MoveVertices) {
        self.show_step(ui, moved.kind, &mut moved.step);
        if let Some(reach) = &mut moved.reach {
            self.number(ui, "proportional", reach, self.speed);
            *reach = reach.max(0.0);
        }
    }

    fn show_step(&mut self, ui: &mut Ui, kind: GestureKind, step: &mut TransformStep) {
        match kind {
            GestureKind::Move => self.vector(ui, "position", &mut step.translation, self.speed),
            GestureKind::Turn => {
                let (axis, angle) = step.rotation.to_axis_angle();
                if let Some(angle) = self.turn(ui, angle) {
                    step.rotation = Quat::from_axis_angle(axis, angle);
                }
            }
            GestureKind::Scale => self.vector(ui, "size", &mut step.scale, SHARE_SPEED),
        }
    }

    fn show_shape(&mut self, ui: &mut Ui, shape: &mut capsule_modelling::operation::adding::AddShape) {
        self.number(ui, "size", &mut shape.size, self.speed);
        if shape.kind.has_sides() {
            self.count(ui, "sides", &mut shape.sides, 3..=MOST_SIDES);
        }
        self.vector(ui, "position", &mut shape.place, self.speed);
    }

    fn title(&mut self, ui: &mut Ui, title: &str) {
        self.count += 1;
        ui.weak(self.texts.interface(title));
    }

    fn number(&mut self, ui: &mut Ui, title: &str, value: &mut f32, speed: f32) {
        self.title(ui, title);
        ui.add_sized(
            [FIELD_WIDTH, ui.spacing().interact_size.y],
            DragValue::new(value).speed(speed).max_decimals(3),
        );
        ui.end_row();
    }

    /// An angle in radians, which the player reads in degrees, and the one they give instead.
    fn turn(&mut self, ui: &mut Ui, angle: f32) -> Option<f32> {
        self.title(ui, "angle");
        let mut degrees = angle.to_degrees();
        let field = DragValue::new(&mut degrees).speed(ANGLE_SPEED).max_decimals(3);
        let field = ui.add_sized(
            [FIELD_WIDTH, ui.spacing().interact_size.y],
            field.suffix("\u{b0}"),
        );
        ui.end_row();
        field.changed().then(|| degrees.to_radians())
    }

    fn pair(&mut self, ui: &mut Ui, title: &str, first: &mut f32, second: &mut f32) {
        self.title(ui, title);
        ui.horizontal(|ui| {
            for value in [first, second] {
                ui.add(DragValue::new(value).speed(SHARE_SPEED).max_decimals(3));
            }
        });
        ui.end_row();
    }

    fn vector(&mut self, ui: &mut Ui, title: &str, value: &mut Vec3, speed: f32) {
        self.title(ui, title);
        ui.horizontal(|ui| {
            for axis in value.as_mut() {
                ui.add(DragValue::new(axis).speed(speed).max_decimals(3));
            }
        });
        ui.end_row();
    }

    fn count(&mut self, ui: &mut Ui, title: &str, value: &mut u32, range: std::ops::RangeInclusive<u32>) {
        self.title(ui, title);
        ui.add_sized(
            [FIELD_WIDTH, ui.spacing().interact_size.y],
            DragValue::new(value).speed(0.1).range(range),
        );
        ui.end_row();
    }

    fn angle(&mut self, ui: &mut Ui, value: &mut f32) {
        self.title(ui, "angle");
        ui.add_sized(
            [FIELD_WIDTH, ui.spacing().interact_size.y],
            DragValue::new(value).range(0.0..=HALF_TURN).suffix("\u{b0}"),
        );
        ui.end_row();
    }

    fn flag(&mut self, ui: &mut Ui, title: &str, value: &mut bool) {
        self.title(ui, title);
        ui.add(Checkbox::without_text(value));
        ui.end_row();
    }
}

/// Name of the text of a gesture.
const fn gesture_title(kind: GestureKind) -> &'static str {
    match kind {
        GestureKind::Move => "move",
        GestureKind::Turn => "turn",
        GestureKind::Scale => "resize",
    }
}

/// Name of the text of what has been done.
const fn operation_title(operation: &EditOperation) -> &'static str {
    match operation {
        EditOperation::MoveImage(_) => "image",
        EditOperation::Assign { .. } => "assign",
        EditOperation::Separate(_) => "separate",
        EditOperation::AddSurface { .. } => "add",
        EditOperation::DuplicateSurfaces(_) => "duplicate",
        EditOperation::Attach { .. } => "attach",
        EditOperation::JoinSurfaces => "join",
        EditOperation::DeleteSurfaces | EditOperation::RemoveJoints => "delete",
        EditOperation::MoveJoints { kind, .. } | EditOperation::PoseJoints { kind, .. } => {
            gesture_title(*kind)
        }
        EditOperation::PlaceJoint { .. } | EditOperation::PoseJoint { .. } => "move",
        EditOperation::InsertKeys { .. } => "insert_keys",
        EditOperation::SetNumbers { .. } | EditOperation::SetKeys(_) => "keys",
        EditOperation::EditKeys(edit) => match edit {
            KeyEdit::Move { .. } => "keys",
            KeyEdit::Delete => "delete",
            KeyEdit::Interpolate(_) => "interpolation",
            KeyEdit::Smooth => "smooth_keys",
        },
        EditOperation::AddJoint { .. } => "add_joint",
        EditOperation::SetParent { .. } => "parent",
        EditOperation::Geometry(operation) => match operation {
            MeshOperation::Move(moved) => gesture_title(moved.kind),
            MeshOperation::Extrude(..) => "extrude",
            MeshOperation::Inset(_) => "inset",
            MeshOperation::Fill(_) => "fill",
            MeshOperation::Bridge(_) => "bridge",
            MeshOperation::Duplicate(..) => "duplicate",
            MeshOperation::Delete(_) => "delete",
            MeshOperation::Dissolve(_) => "dissolve",
            MeshOperation::Merge(_) => "merge",
            MeshOperation::Subdivide(_) => "subdivide",
            MeshOperation::CutLoop(_) => "loop_cut",
            MeshOperation::Triangulate(_) => "triangulate",
            MeshOperation::JoinTriangles(_) => "join_triangles",
            MeshOperation::Flip(_) => "flip",
            MeshOperation::Recalculate(_) | MeshOperation::Shade(_) => "normals",
            MeshOperation::AddShape(_) => "add",
            MeshOperation::ProjectImage(_) => "image",
            MeshOperation::AssignWeight(_) | MeshOperation::SmoothWeights(_) => "weights",
        },
    }
}
