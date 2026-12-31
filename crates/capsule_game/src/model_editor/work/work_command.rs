use capsule_model::animation::Interpolation;
use capsule_modelling::mesh::selection::SelectionMode;
use capsule_modelling::movement::KeyKind;
use capsule_modelling::operation::adding::ShapeKind;
use capsule_modelling::operation::building::ExtrudeKind;
use capsule_modelling::operation::removing::{DeleteKind, MergeKind};
use capsule_modelling::session::SeparateKind;
use capsule_modelling::transform::GestureKind;

use super::{WorkMenu, channel_title, material_title};

/// Something the player asks for with a key or in a menu.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WorkCommand {
    /// Work on the geometry, or on the whole objects.
    ToggleMesh,
    /// Select another kind of thing.
    Mode(SelectionMode),
    /// Select everything.
    SelectAll,
    /// Select nothing.
    SelectNone,
    /// Select what is not selected.
    Invert,
    /// Select what is linked to what is selected.
    SelectLinked,
    /// Select what is linked to what is under the mouse.
    SelectLinkedUnder,
    /// Select what is around too.
    Grow,
    /// Leave what is on the border.
    Shrink,
    /// Draw a rectangle around what to select.
    Box,
    /// Move, turn or resize what is selected.
    Transform(GestureKind),
    /// Pull what is selected.
    Extrude(ExtrudeKind),
    /// Add a border inside the faces.
    Inset,
    /// Cut a ring of faces.
    CutLoop,
    /// Copy what is selected.
    Duplicate,
    /// Take what is selected away.
    Delete(DeleteKind),
    /// Take what is selected away without leaving a hole.
    Dissolve,
    /// Make a single vertex.
    Merge(MergeKind),
    /// Add a face.
    Fill,
    /// Add faces between two lines.
    Bridge,
    /// Cut the edges.
    Subdivide,
    /// Cut the faces into triangles.
    Triangulate,
    /// Make squares of the triangles.
    JoinTriangles,
    /// Make the faces look the other way.
    Flip,
    /// Make the faces look outside, or inside.
    Recalculate {
        /// Whether it is inside.
        is_inside: bool,
    },
    /// Light the faces as round ones.
    ShadeSmooth,
    /// Light the faces as flat ones.
    ShadeFlat,
    /// Add a shape.
    Add(ShapeKind),
    /// Make a surface of its own.
    Separate(SeparateKind),
    /// Give the faces to the surface that is selected in the tree.
    Assign,
    /// Make a single surface of several ones.
    Join,
    /// Put the image as it is seen from the camera.
    ProjectView,
    /// Put the image along the axes.
    ProjectBox,
    /// Put the whole image on each face.
    ProjectFill,
    /// Lay the faces flat on the image.
    ProjectPieces,
    /// Make the joints of neighbours closer.
    SmoothWeights,
    /// Open a list of commands where the mouse is.
    Open(WorkMenu),
    /// Go back.
    Undo,
    /// Do it again.
    Redo,
    /// See through the faces.
    SeeThrough,
    /// Follow steps.
    Snap,
    /// Move what is around too.
    Proportional,
    /// Add a joint below the one that is selected.
    AddJoint,
    /// Move a joint without what it carries.
    JointAlone,
    /// Keep how the selected joints and materials are at this frame of the movement.
    InsertKeys(KeyKind),
    /// Choose every key, or none.
    SelectKeys {
        /// Whether it is every key.
        is_all: bool,
    },
    /// Copy the keys that are chosen.
    CopyKeys,
    /// Put the copied keys at this frame.
    PasteKeys,
    /// Copy the keys that are chosen to the other parts that are selected.
    SpreadKeys,
    /// Take the keys that are chosen away.
    DeleteKeys,
    /// Change how the values go from the keys that are chosen to the next ones.
    Interpolate(Interpolation),
    /// Make the curves of the keys that are chosen smooth.
    SmoothKeys,
}

impl WorkCommand {
    /// Name of its text.
    pub const fn title(self) -> &'static str {
        match self {
            Self::ToggleMesh => "edit_mesh",
            Self::Mode(SelectionMode::Vertices) => "vertices",
            Self::Mode(SelectionMode::Edges) => "edges",
            Self::Mode(SelectionMode::Faces) => "faces",
            Self::SelectAll => "select_all",
            Self::SelectNone => "select_none",
            Self::Invert => "select_inverse",
            Self::SelectLinked | Self::SelectLinkedUnder => "select_linked",
            Self::Grow => "select_more",
            Self::Shrink => "select_less",
            Self::Box => "select_box",
            Self::Transform(GestureKind::Move) => "move",
            Self::Transform(GestureKind::Turn) => "turn",
            Self::Transform(GestureKind::Scale) => "resize",
            Self::Extrude(ExtrudeKind::Region) => "extrude",
            Self::Extrude(ExtrudeKind::EachFace) => "extrude_faces",
            Self::Inset => "inset",
            Self::CutLoop => "loop_cut",
            Self::Duplicate => "duplicate",
            Self::Delete(DeleteKind::Vertices) => "vertices",
            Self::Delete(DeleteKind::Edges) => "edges",
            Self::Delete(DeleteKind::Faces) => "faces",
            Self::Delete(DeleteKind::OnlyFaces) => "only_faces",
            Self::Dissolve => "dissolve",
            Self::Merge(MergeKind::Centre) => "merge_centre",
            Self::Merge(MergeKind::Last) => "merge_last",
            Self::Merge(MergeKind::Each) => "merge_each",
            Self::Merge(MergeKind::Distance(_)) => "merge_distance",
            Self::Fill => "fill",
            Self::Bridge => "bridge",
            Self::Subdivide => "subdivide",
            Self::Triangulate => "triangulate",
            Self::JoinTriangles => "join_triangles",
            Self::Flip => "flip",
            Self::Recalculate { is_inside: false } => "face_outside",
            Self::Recalculate { is_inside: true } => "face_inside",
            Self::ShadeSmooth => "shade_smooth",
            Self::ShadeFlat => "shade_flat",
            Self::Add(kind) => shape_title(kind),
            Self::Separate(SeparateKind::Selected) => "separate",
            Self::Separate(SeparateKind::Pieces) => "separate_pieces",
            Self::Assign => "assign",
            Self::Join => "join",
            Self::ProjectView => "project_view",
            Self::ProjectBox => "project_box",
            Self::ProjectFill => "project_fill",
            Self::ProjectPieces => "project_pieces",
            Self::SmoothWeights => "smooth_weights",
            Self::Open(menu) => menu_title(menu),
            Self::Undo => "undo",
            Self::Redo => "redo",
            Self::SeeThrough => "see_through",
            Self::Snap => "snap",
            Self::Proportional => "proportional",
            Self::AddJoint => "joint",
            Self::JointAlone => "joint_alone",
            Self::InsertKeys(KeyKind::All) => "all",
            Self::InsertKeys(KeyKind::Joint(kind)) => channel_title(kind),
            Self::InsertKeys(KeyKind::Material(property)) => material_title(property),
            Self::SelectKeys { is_all: true } => "select_all",
            Self::SelectKeys { is_all: false } => "select_none",
            Self::CopyKeys => "copy",
            Self::PasteKeys => "paste",
            Self::SpreadKeys => "copy_to_parts",
            Self::DeleteKeys => "delete",
            Self::Interpolate(Interpolation::Hold) => "hold_value",
            Self::Interpolate(Interpolation::Linear) => "straight",
            Self::Interpolate(Interpolation::Curve) => "curve",
            Self::SmoothKeys => "smooth_keys",
        }
    }
}

/// Name of the text of a list of commands.
const fn menu_title(menu: WorkMenu) -> &'static str {
    match menu {
        WorkMenu::Select => "select",
        WorkMenu::Add => "add",
        WorkMenu::Change => "change",
        WorkMenu::Delete => "delete",
        WorkMenu::Merge => "merge",
        WorkMenu::Separate => "separate",
        WorkMenu::Normals => "normals",
        WorkMenu::Image => "image",
        WorkMenu::InsertKeys => "insert_keys",
        WorkMenu::Interpolation => "interpolation",
        WorkMenu::Keys => "keys",
    }
}

/// Name of the text of a shape.
const fn shape_title(kind: ShapeKind) -> &'static str {
    match kind {
        ShapeKind::Plane => "shape_plane",
        ShapeKind::Cube => "shape_cube",
        ShapeKind::Circle => "shape_circle",
        ShapeKind::Sphere => "shape_sphere",
        ShapeKind::RoundSphere => "shape_round_sphere",
        ShapeKind::Cylinder => "shape_cylinder",
        ShapeKind::Cone => "shape_cone",
        ShapeKind::Torus => "shape_torus",
    }
}
