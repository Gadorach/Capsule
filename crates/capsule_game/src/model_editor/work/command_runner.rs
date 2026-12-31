use capsule_modelling::mesh::selection::MeshSelection;
use capsule_modelling::operation::MeshOperation;
use capsule_modelling::operation::adding::{AddShape, ShapeKind};
use capsule_modelling::operation::building::{Bridge, Extrude, Fill};
use capsule_modelling::operation::cutting::{JoinTriangles, Subdivide, Triangulate};
use capsule_modelling::operation::dressing::{ProjectImage, ProjectionKind, SmoothWeights};
use capsule_modelling::operation::facing::{Flip, Recalculate, Shade};
use capsule_modelling::operation::removing::{Delete, Dissolve, Merge};
use capsule_modelling::outline::{NodeSelection, OutlineNode};
use capsule_modelling::session::{EditOperation, GestureEffect};
use capsule_modelling::sight::SightArea;
use capsule_modelling::skeleton::JointReach;
use capsule_modelling::transform::GestureKind;

use super::loop_cut_aim::LoopCutAim;
use super::{QuickMenu, WorkCommand, WorkTools};
use crate::free_view::WorkView;
use crate::model_editor::opened::OpenedModel;

/// Largest angle between two faces of the same flat piece of the image, in degrees.
const PIECE_ANGLE: f32 = 50.0;

impl WorkTools {
    /// Does what the player asks for.
    pub fn run(&mut self, command: WorkCommand, opened: &mut OpenedModel, view: &WorkView) {
        opened.notice = None;
        if self.choose(command, opened, view) || self.change_keys(command, opened) {
            return;
        }
        let kind = GestureKind::Move;
        match command {
            WorkCommand::ToggleMesh => self.toggle_mesh(opened),
            WorkCommand::Transform(kind) => self.begin(GestureEffect::Transform, kind, opened, view),
            WorkCommand::Extrude(kind) => {
                let extrude = Extrude {
                    kind,
                    surface: opened.surface_for_faces(),
                };
                self.begin(GestureEffect::Extrude(extrude), GestureKind::Move, opened, view);
            }
            WorkCommand::Inset => {
                self.begin(GestureEffect::Inset { is_each_face: false }, kind, opened, view);
            }
            WorkCommand::Duplicate => self.begin(GestureEffect::Duplicate, kind, opened, view),
            WorkCommand::CutLoop => self.cut = Some(LoopCutAim::NONE),
            WorkCommand::Box => self.is_boxing = true,
            WorkCommand::Open(menu) => {
                self.menu = Some(QuickMenu {
                    menu,
                    place: view.mouse,
                });
            }
            WorkCommand::Undo => opened.session.undo(),
            WorkCommand::Redo => opened.session.redo(),
            WorkCommand::SeeThrough => self.sees_through = !self.sees_through,
            WorkCommand::Snap => self.snaps = !self.snaps,
            WorkCommand::Proportional => self.is_proportional = !self.is_proportional,
            WorkCommand::JointAlone => {
                self.joint_reach = match self.joint_reach {
                    JointReach::Branch => JointReach::Alone,
                    JointReach::Alone => JointReach::Branch,
                };
            }
            _ => {
                if let Some(operation) = operation(command, opened, view) {
                    opened.operate(operation);
                }
            }
        }
    }

    /// Changes what is selected, and tells whether it is what the command does.
    fn choose(&mut self, command: WorkCommand, opened: &mut OpenedModel, view: &WorkView) -> bool {
        if !opened.is_shaping() {
            return choose_objects(command, opened);
        }
        let shown = opened.shown.clone();
        let select = |mesh: &capsule_modelling::mesh::EditMesh, selection: &MeshSelection| {
            let mut chosen = match command {
                WorkCommand::SelectAll => MeshSelection::all(mesh, selection.mode()),
                WorkCommand::SelectNone => MeshSelection::none(selection.mode()),
                WorkCommand::Invert => selection.inverted(mesh),
                WorkCommand::SelectLinked => selection.linked(mesh),
                WorkCommand::Grow => selection.grown(mesh),
                WorkCommand::Shrink => selection.shrunk(mesh),
                WorkCommand::Mode(mode) => {
                    let mut chosen = selection.clone();
                    chosen.set_mode(mesh, mode);
                    chosen
                }
                _ => return None,
            };
            chosen.leave_unseen(mesh, |surface| shown.shows(surface));
            Some(chosen)
        };
        if let WorkCommand::Mode(mode) = command {
            self.mode = mode;
        }
        if command == WorkCommand::SelectLinkedUnder {
            self.choose_linked(opened, view);
            return true;
        }
        let mut is_choice = false;
        opened.session.select(|mesh, selection| {
            let chosen = select(mesh, selection);
            is_choice = chosen.is_some();
            chosen.unwrap_or_else(|| selection.clone())
        });
        is_choice
    }

    /// Selects what is linked to what is under the mouse with the rest.
    fn choose_linked(&self, opened: &mut OpenedModel, view: &WorkView) {
        let area = SightArea {
            centre: view.position(),
            reach: f32::INFINITY,
        };
        let element = opened
            .sight()
            .nearest(self.mode, &view.space, &area, self.sees_through);
        opened.session.select(|mesh, selection| {
            let mut under = MeshSelection::none(selection.mode());
            under.change(mesh, element, true);
            let vertices = under.linked(mesh).vertices;
            let all = vertices.union(&selection.vertices).copied();
            MeshSelection::of_vertices(mesh, selection.mode(), all)
        });
    }

    /// Works on the geometry of the part that is chosen, or on the whole objects again.
    fn toggle_mesh(&self, opened: &mut OpenedModel) {
        if opened.is_shaping() {
            opened.session.leave();
            return;
        }
        let part = opened.chosen_part();
        let entered = opened.session.enter(part, self.mode);
        opened.follow_result(entered);
    }
}

/// Changes which objects are chosen, and tells whether it is what the command does.
fn choose_objects(command: WorkCommand, opened: &mut OpenedModel) -> bool {
    let nodes = &opened.session.state().nodes;
    let mut chosen = NodeSelection::default();
    match command {
        WorkCommand::SelectNone => {}
        WorkCommand::SelectAll | WorkCommand::Invert => {
            let before = if command == WorkCommand::Invert {
                nodes.surfaces(opened.document())
            } else {
                Default::default()
            };
            let surfaces = 0..opened.document().surfaces.len();
            let surfaces = surfaces.filter(|surface| opened.sees(*surface) && !before.contains(surface));
            surfaces.for_each(|surface| chosen.add(OutlineNode::Surface(surface)));
        }
        _ => return false,
    }
    opened.session.choose(chosen);
    true
}

/// What a command does at once to what is selected.
fn operation(command: WorkCommand, opened: &OpenedModel, view: &WorkView) -> Option<EditOperation> {
    let front = -view.forward();
    let surface = opened.surface_for_faces();
    let is_shaping = opened.is_shaping();
    let image = |kind| MeshOperation::ProjectImage(ProjectImage { kind });
    let is_on_joints = opened.session.state().is_on_joints();
    Some(EditOperation::Geometry(match command {
        WorkCommand::Delete(_) if is_on_joints => return Some(EditOperation::RemoveJoints),
        WorkCommand::AddJoint => {
            let (part, parent) = opened.chosen_joint();
            return Some(EditOperation::AddJoint { part, parent });
        }
        WorkCommand::Delete(_) if !is_shaping => return Some(EditOperation::DeleteSurfaces),
        WorkCommand::Delete(kind) => MeshOperation::Delete(Delete { kind }),
        WorkCommand::Dissolve => MeshOperation::Dissolve(Dissolve),
        WorkCommand::Merge(kind) => MeshOperation::Merge(Merge { kind }),
        WorkCommand::Fill => MeshOperation::Fill(Fill { front, surface }),
        WorkCommand::Bridge => MeshOperation::Bridge(Bridge { front, surface }),
        WorkCommand::Subdivide => MeshOperation::Subdivide(Subdivide::default()),
        WorkCommand::Triangulate => MeshOperation::Triangulate(Triangulate),
        WorkCommand::JoinTriangles => MeshOperation::JoinTriangles(JoinTriangles::default()),
        WorkCommand::Flip => MeshOperation::Flip(Flip),
        WorkCommand::Recalculate { is_inside } => MeshOperation::Recalculate(Recalculate { is_inside }),
        WorkCommand::ShadeSmooth => MeshOperation::Shade(Shade::SMOOTH),
        WorkCommand::ShadeFlat => MeshOperation::Shade(Shade::FLAT),
        WorkCommand::Add(kind) => return Some(shape(kind, opened, view)),
        WorkCommand::Separate(kind) => return Some(EditOperation::Separate(kind)),
        WorkCommand::Assign => return Some(EditOperation::Assign { surface }),
        WorkCommand::Join => return Some(EditOperation::JoinSurfaces),
        WorkCommand::ProjectView => image(ProjectionKind::View(view.camera.rotation())),
        WorkCommand::ProjectBox => image(ProjectionKind::Box),
        WorkCommand::ProjectFill => image(ProjectionKind::Fill),
        WorkCommand::ProjectPieces => image(ProjectionKind::Pieces(PIECE_ANGLE)),
        WorkCommand::SmoothWeights => MeshOperation::SmoothWeights(SmoothWeights::default()),
        WorkCommand::ToggleMesh
        | WorkCommand::Mode(_)
        | WorkCommand::SelectAll
        | WorkCommand::SelectNone
        | WorkCommand::Invert
        | WorkCommand::SelectLinked
        | WorkCommand::SelectLinkedUnder
        | WorkCommand::Grow
        | WorkCommand::Shrink
        | WorkCommand::Box
        | WorkCommand::Transform(_)
        | WorkCommand::Extrude(_)
        | WorkCommand::Inset
        | WorkCommand::CutLoop
        | WorkCommand::Duplicate
        | WorkCommand::Open(_)
        | WorkCommand::Undo
        | WorkCommand::Redo
        | WorkCommand::SeeThrough
        | WorkCommand::Snap
        | WorkCommand::Proportional
        | WorkCommand::JointAlone
        | WorkCommand::InsertKeys(_)
        | WorkCommand::SelectKeys { .. }
        | WorkCommand::CopyKeys
        | WorkCommand::PasteKeys
        | WorkCommand::SpreadKeys
        | WorkCommand::DeleteKeys
        | WorkCommand::Interpolate(_)
        | WorkCommand::SmoothKeys => return None,
    }))
}

/// A shape as large as a square of the floor, where the camera looks.
fn shape(kind: ShapeKind, opened: &OpenedModel, view: &WorkView) -> EditOperation {
    let (part, joint) = opened.chosen_joint();
    let shape = AddShape {
        kind,
        place: view.camera.focus(),
        size: view.camera.square(),
        surface: opened.surface_for_faces(),
        joint: u16::try_from(joint).unwrap_or_default(),
        ..AddShape::default()
    };
    if opened.is_shaping() {
        EditOperation::Geometry(MeshOperation::AddShape(shape))
    } else {
        EditOperation::AddSurface { part, shape }
    }
}
