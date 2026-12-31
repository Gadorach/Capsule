use super::image_work::{assign, move_image};
use super::joint_work::{add_joint, move_joints, place_joint, remove_joints, set_parent};
use super::mesh_work::change_selected;
use super::movement_work::{edit_keys, insert_keys, pose_joint, pose_joints, set_keys, set_numbers};
use super::surface_work::{
    add_surface, attach_surfaces, change_surfaces, delete_surfaces, duplicate_surfaces, join_surfaces,
    separate,
};
use super::{EditFailure, EditMode, EditState, SeparateKind};
use crate::movement::{KeyEdit, KeyKind, KeyProperty};
use crate::operation::adding::AddShape;
use crate::operation::dressing::MoveImage;
use crate::operation::{MeshOperation, MoveVertices};
use crate::skeleton::{JointPlace, JointReach};
use crate::transform::{GestureKind, TransformStep};

/// Something done to a model, which can be done again with other values.
///
/// Its places and its directions are those of the whole model at rest.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EditOperation {
    /// Changes the geometry that is selected, or the whole of the selected surfaces.
    Geometry(MeshOperation),
    /// Moves what is selected on the image.
    MoveImage(MoveImage),
    /// Gives the selected faces to a surface.
    Assign {
        /// The surface.
        surface: usize,
    },
    /// Makes surfaces of some faces.
    Separate(SeparateKind),
    /// Adds a surface made of a simple shape, on a joint of a part.
    AddSurface {
        /// The part.
        part: usize,
        /// The shape, whose joint carries the surface.
        shape: AddShape,
    },
    /// Adds a copy of the selected surfaces, which goes further.
    DuplicateSurfaces(MoveVertices),
    /// Makes a joint carry the whole of the selected surfaces of its part.
    Attach {
        /// The part.
        part: usize,
        /// The joint, by its position in the part.
        joint: u16,
    },
    /// Makes a single surface of those that are selected in the part of the last one.
    JoinSurfaces,
    /// Takes the selected surfaces away.
    DeleteSurfaces,
    /// Moves, turns or resizes the selected joints.
    MoveJoints {
        /// Which of the three it is.
        kind: GestureKind,
        /// How they go.
        step: TransformStep,
        /// What goes with them.
        reach: JointReach,
    },
    /// Puts a joint somewhere from its parent.
    PlaceJoint {
        /// The part.
        part: usize,
        /// The joint, by its position in the part.
        joint: usize,
        /// Where it goes.
        place: JointPlace,
        /// What goes with it.
        reach: JointReach,
    },
    /// Adds a joint below another one.
    AddJoint {
        /// The part.
        part: usize,
        /// The other one, by its position in the part.
        parent: usize,
    },
    /// Makes a joint follow another one, everything staying where it is.
    SetParent {
        /// The part.
        part: usize,
        /// The joint, by its position in the part.
        joint: usize,
        /// The other one.
        parent: usize,
    },
    /// Takes the selected joints away, those above them carrying what they did.
    RemoveJoints,
    /// Moves, turns or resizes the selected joints at a frame of the movement, which gets keys there.
    PoseJoints {
        /// Which of the three it is.
        kind: GestureKind,
        /// The frame.
        frame: f32,
        /// How they go.
        step: TransformStep,
    },
    /// Puts a joint somewhere from its parent at a frame of the movement, which gets keys there.
    PoseJoint {
        /// The joint, by its position in the part that the movement moves.
        joint: usize,
        /// The frame.
        frame: f32,
        /// Where it goes.
        place: JointPlace,
    },
    /// Keeps how the selected joints and materials are at a frame of the movement.
    InsertKeys {
        /// The frame.
        frame: f32,
        /// What is kept.
        kind: KeyKind,
    },
    /// Gives something numbers at a frame of the movement, which gets keys there.
    SetNumbers {
        /// What is changed.
        property: KeyProperty,
        /// The frame.
        frame: f32,
        /// Its numbers, those that it does not have being left out.
        numbers: [f32; 3],
    },
    /// Gives the keys that are chosen the same numbers, those that they do not change being left out.
    SetKeys([f32; 3]),
    /// Changes the keys that are chosen.
    EditKeys(KeyEdit),
}

impl EditOperation {
    /// Does it to what is selected.
    pub(super) fn apply(&self, state: &mut EditState) -> Result<(), EditFailure> {
        match *self {
            Self::Geometry(operation) => match state.mode {
                EditMode::Mesh(_) => change_selected(state, &operation),
                EditMode::Objects => change_surfaces(state, &operation),
            },
            Self::MoveImage(moved) => move_image(state, moved),
            Self::Assign { surface } => assign(state, surface),
            Self::Separate(kind) => separate(state, kind),
            Self::AddSurface { part, shape } => add_surface(state, part, &shape),
            Self::DuplicateSurfaces(moved) => duplicate_surfaces(state, moved),
            Self::Attach { part, joint } => attach_surfaces(state, part, joint),
            Self::JoinSurfaces => join_surfaces(state),
            Self::DeleteSurfaces => delete_surfaces(state),
            Self::MoveJoints { step, reach, .. } => move_joints(state, &step, reach),
            Self::PlaceJoint {
                part,
                joint,
                place,
                reach,
            } => place_joint(state, [part, joint], place, reach),
            Self::AddJoint { part, parent } => add_joint(state, part, parent),
            Self::SetParent { part, joint, parent } => set_parent(state, [part, joint], parent),
            Self::RemoveJoints => remove_joints(state),
            Self::PoseJoints { frame, step, .. } => pose_joints(state, frame, &step),
            Self::PoseJoint { joint, frame, place } => pose_joint(state, joint, frame, &place),
            Self::InsertKeys { frame, kind } => insert_keys(state, frame, kind),
            Self::SetNumbers {
                property,
                frame,
                numbers,
            } => set_numbers(state, property, frame, numbers),
            Self::SetKeys(numbers) => set_keys(state, numbers),
            Self::EditKeys(edit) => edit_keys(state, edit),
        }
    }
}
