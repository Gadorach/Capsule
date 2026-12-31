use std::sync::Arc;

use capsule_model::skeleton::Attachment;

use super::{EditFailure, EditHistory, EditMode, EditOperation, EditState, MeshWork};
use crate::document::ModelDocument;
use crate::mesh::EditMesh;
use crate::mesh::selection::{MeshSelection, SelectionMode};
use crate::movement::KeySelection;
use crate::outline::NodeSelection;

/// The work on a model: what it is now, what it was, and what is being done to it.
#[derive(Debug, Clone, Default)]
pub struct EditSession {
    state: EditState,
    history: EditHistory<EditState>,
    /// The last thing done, while nothing else has changed.
    last: Option<DoneOperation>,
    /// Whether the last thing done waits for its values.
    is_open: bool,
    /// What the last change of a value was about, while it goes on.
    changing: Option<&'static str>,
}

/// Something that has been done, with what it has been done to.
#[derive(Debug, Clone)]
struct DoneOperation {
    before: EditState,
    operation: EditOperation,
}

impl EditSession {
    /// Starts to work on a model whose body holds some parts.
    #[must_use]
    pub fn new(document: ModelDocument, held: Arc<[Attachment]>) -> Self {
        Self {
            state: EditState {
                document,
                held,
                ..EditState::default()
            },
            ..Self::default()
        }
    }

    /// The model as it is now, with what is selected in it.
    #[must_use]
    pub const fn state(&self) -> &EditState {
        &self.state
    }

    /// The model as it is now.
    #[must_use]
    pub const fn document(&self) -> &ModelDocument {
        &self.state.document
    }

    /// Changes what is chosen in the tree.
    pub fn choose(&mut self, nodes: NodeSelection) {
        if nodes != self.state.nodes {
            self.record();
            self.state.nodes = nodes;
        }
    }

    /// Plays another movement, or shows the model at rest.
    pub fn play(&mut self, movement: Option<usize>) {
        if movement != self.state.movement {
            self.record();
            self.state.movement = movement;
            self.state.keys = KeySelection::default();
        }
    }

    /// Goes to a frame of the movement, which is not undone.
    pub const fn go_to(&mut self, frame: f32) {
        self.state.frame = frame;
    }

    /// Changes which keys of the movement are chosen.
    pub fn choose_keys(&mut self, keys: KeySelection) {
        if keys != self.state.keys {
            self.record();
            self.state.keys = keys;
        }
    }

    /// Changes what is selected of the geometry.
    pub fn select(&mut self, select: impl FnOnce(&EditMesh, &MeshSelection) -> MeshSelection) {
        let Some((work, mesh)) = self.state.mesh() else {
            return;
        };
        let selection = select(mesh, &work.selection);
        if selection != work.selection {
            let work = MeshWork {
                part: work.part,
                selection,
                image: work.image.clone(),
            };
            self.record();
            self.state.mode = EditMode::Mesh(work);
        }
    }

    /// Changes which corners are selected on the image.
    pub fn select_image(&mut self, select: impl FnOnce(&EditMesh, &mut MeshWork)) {
        let Some((work, mesh)) = self.state.mesh() else {
            return;
        };
        let mut changed = work.clone();
        select(mesh, &mut changed);
        if changed != *work {
            self.record();
            self.state.mode = EditMode::Mesh(changed);
        }
    }

    /// Works on the geometry of a part.
    ///
    /// # Errors
    /// Fails when the geometry of the part does not fit the file of the model.
    pub fn enter(&mut self, part: usize, mode: SelectionMode) -> Result<(), EditFailure> {
        let geometry = self.state.document.geometry(part)?;
        self.record();
        let chosen = self.state.nodes.surfaces(&self.state.document);
        let faces = geometry.faces.iter();
        let faces = faces.filter(|(_, face)| chosen.contains(&face.surface));
        let selection = MeshSelection::of_faces(&geometry, mode, faces.map(|(face, _)| face));
        self.state.document.keep_geometry(part, geometry);
        self.state.mode = EditMode::Mesh(MeshWork {
            part,
            selection,
            ..MeshWork::default()
        });
        Ok(())
    }

    /// Works on the joints and the surfaces again.
    pub fn leave(&mut self) {
        if self.state.mode != EditMode::Objects {
            self.record();
            self.state.mode = EditMode::Objects;
        }
    }

    /// Does something.
    ///
    /// # Errors
    /// Fails when it cannot be done, the model staying as it was.
    pub fn operate(&mut self, operation: EditOperation) -> Result<(), EditFailure> {
        self.start(operation)?;
        self.confirm();
        Ok(())
    }

    /// Does something that has no value the player could change afterwards.
    ///
    /// # Errors
    /// Fails when it cannot be done, the model staying as it was.
    pub fn perform(
        &mut self,
        change: impl FnOnce(&mut EditState) -> Result<(), EditFailure>,
    ) -> Result<(), EditFailure> {
        self.confirm();
        let mut state = self.state.clone();
        change(&mut state)?;
        self.record();
        self.state = state;
        Ok(())
    }

    /// Does something whose values are still to come.
    ///
    /// # Errors
    /// Fails when it cannot be done, the model staying as it was.
    pub fn start(&mut self, operation: EditOperation) -> Result<(), EditFailure> {
        self.confirm();
        let mut state = self.state.clone();
        operation.apply(&mut state)?;
        let before = std::mem::replace(&mut self.state, state);
        self.last = Some(DoneOperation { before, operation });
        self.is_open = true;
        self.changing = None;
        Ok(())
    }

    /// Does the last thing again with other values.
    ///
    /// # Errors
    /// Fails when it cannot be done with these values, the model staying as it was.
    pub fn adjust(&mut self, operation: EditOperation) -> Result<(), EditFailure> {
        let Some(last) = &mut self.last else {
            return Ok(());
        };
        if last.operation != operation {
            let mut state = last.before.clone();
            operation.apply(&mut state)?;
            last.operation = operation;
            self.state = state;
        }
        Ok(())
    }

    /// Keeps what has been started.
    pub fn confirm(&mut self) {
        if let Some(last) = self.last.as_ref().filter(|_| self.is_open) {
            self.history.record(last.before.clone());
        }
        self.is_open = false;
    }

    /// Takes away what has been started.
    pub fn abandon(&mut self) {
        if let Some(last) = self.last.take_if(|_| self.is_open) {
            self.state = last.before;
        }
        self.is_open = false;
    }

    /// The last thing done, while its values can still be changed.
    #[must_use]
    pub fn last(&self) -> Option<&EditOperation> {
        self.last.as_ref().map(|last| &last.operation)
    }

    /// What the last thing has been done to.
    #[must_use]
    pub fn before(&self) -> Option<&EditState> {
        self.last.as_ref().map(|last| &last.before)
    }

    /// Whether something has been started, and neither kept nor taken away yet.
    #[must_use]
    pub const fn is_open(&self) -> bool {
        self.is_open
    }

    /// Changes values of the model.
    ///
    /// Changes of the same thing that follow one another are undone together until [`Self::end_change`].
    pub fn change(&mut self, about: &'static str, change: impl FnOnce(&mut EditState)) {
        if self.changing != Some(about) {
            self.record();
        }
        self.changing = Some(about);
        change(&mut self.state);
    }

    /// Does something whose values go on changing until [`Self::end_change`].
    ///
    /// # Errors
    /// Fails when it cannot be done, the model staying as it was.
    pub fn go_on(&mut self, about: &'static str, operation: EditOperation) -> Result<(), EditFailure> {
        if self.changing == Some(about) && self.last.is_some() {
            return self.adjust(operation);
        }
        self.operate(operation)?;
        self.changing = Some(about);
        Ok(())
    }

    /// Makes the next change of a value one of its own.
    pub const fn end_change(&mut self) {
        self.changing = None;
    }

    /// Goes back before the last change.
    pub fn undo(&mut self) {
        if self.is_open {
            self.abandon();
            return;
        }
        if self.history.undo(&mut self.state) {
            self.forget();
        }
    }

    /// Does what was undone again.
    pub fn redo(&mut self) {
        if !self.is_open && self.history.redo(&mut self.state) {
            self.forget();
        }
    }

    /// Whether there is something to undo.
    #[must_use]
    pub fn can_undo(&self) -> bool {
        self.is_open || self.history.can_undo()
    }

    /// Whether there is something to do again.
    #[must_use]
    pub const fn can_redo(&self) -> bool {
        !self.is_open && self.history.can_redo()
    }

    /// Remembers the model before a change.
    fn record(&mut self) {
        self.confirm();
        self.history.record(self.state.clone());
        self.forget();
    }

    /// Nothing can be adjusted any more.
    fn forget(&mut self) {
        self.last = None;
        self.changing = None;
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use super::*;
    use crate::document::ModelAssembly;
    use crate::document::testing::two_parts;
    use crate::operation::removing::{Delete, DeleteKind};
    use crate::operation::{MeshOperation, MoveVertices, OperationRefusal};
    use crate::outline::OutlineNode;
    use crate::session::SeparateKind;
    use crate::transform::TransformStep;

    fn session() -> EditSession {
        EditSession::new(two_parts(), Arc::default())
    }

    fn moved(translation: Vec3) -> MoveVertices {
        MoveVertices {
            step: TransformStep {
                translation,
                ..TransformStep::default()
            },
            ..MoveVertices::default()
        }
    }

    /// The highest place along Z of each surface.
    fn heights(session: &EditSession) -> Vec<f32> {
        let mut assembly = ModelAssembly::default();
        assembly.follow(session.document()).expect("a model");
        let highest = |mesh: &Arc<capsule_model::mesh::Mesh>| {
            let heights = mesh.vertices.iter().map(|vertex| vertex.position.z);
            heights.fold(f32::NEG_INFINITY, f32::max)
        };
        assembly.meshes.iter().map(highest).collect()
    }

    #[test]
    fn what_is_done_can_be_adjusted_and_undone() {
        let mut session = session();
        session.enter(0, SelectionMode::Faces).expect("a part");
        session.select(|mesh, selection| MeshSelection::all(mesh, selection.mode()));
        let lift = |height: f32| EditOperation::Geometry(MeshOperation::Move(moved(Vec3::Z * height)));
        session.operate(lift(2.0)).expect("some faces");
        assert_eq!(heights(&session), [2.0, 2.0, 0.0]);
        session.adjust(lift(5.0)).expect("some faces");
        assert_eq!(heights(&session), [5.0, 5.0, 0.0]);
        session.undo();
        assert_eq!(heights(&session), [0.0; 3]);
        assert_eq!(session.last(), None);
        session.redo();
        assert_eq!(heights(&session), [5.0, 5.0, 0.0]);
    }

    #[test]
    fn what_is_abandoned_leaves_no_trace() {
        let mut session = session();
        session.choose(NodeSelection::only(OutlineNode::Surface(2)));
        let lift = EditOperation::Geometry(MeshOperation::Move(moved(Vec3::Z)));
        session.start(lift).expect("a surface");
        assert_eq!(heights(&session), [0.0, 0.0, 1.0]);
        session.abandon();
        assert_eq!(heights(&session), [0.0; 3]);
        session.undo();
        assert!(session.state().nodes.is_empty() && !session.can_undo());
    }

    #[test]
    fn a_surface_that_moves_leaves_the_others_where_they_are() {
        let mut session = session();
        session.choose(NodeSelection::only(OutlineNode::Surface(0)));
        let lift = EditOperation::Geometry(MeshOperation::Move(moved(Vec3::Z)));
        session.operate(lift).expect("a surface");
        assert_eq!(heights(&session), [1.0, 0.0, 0.0]);
    }

    #[test]
    fn surfaces_are_copied_joined_and_taken_away() {
        let mut session = session();
        session.choose(NodeSelection::only(OutlineNode::Surface(1)));
        session
            .operate(EditOperation::DuplicateSurfaces(moved(Vec3::Z * 3.0)))
            .expect("a surface");
        assert_eq!(heights(&session), [0.0, 0.0, 0.0, 3.0]);
        let mut nodes = NodeSelection::only(OutlineNode::Surface(3));
        nodes.add(OutlineNode::Surface(0));
        session.choose(nodes);
        session
            .operate(EditOperation::JoinSurfaces)
            .expect("two surfaces");
        assert_eq!(heights(&session), [3.0, 0.0, 0.0, f32::NEG_INFINITY]);
        assert!(session.document().surfaces[3].is_removed);
        session.operate(EditOperation::DeleteSurfaces).expect("a surface");
        assert_eq!(
            heights(&session),
            [f32::NEG_INFINITY, 0.0, 0.0, f32::NEG_INFINITY]
        );
        let refused = session.operate(EditOperation::DeleteSurfaces);
        assert_eq!(
            refused,
            Err(EditFailure::Refused(OperationRefusal::NothingSelected))
        );
    }

    #[test]
    fn faces_that_are_separated_become_a_surface() {
        let mut session = session();
        session.enter(0, SelectionMode::Faces).expect("a part");
        session.select(|mesh, _| {
            let last = mesh
                .faces
                .iter()
                .filter(|(_, face)| face.surface == 1)
                .map(|(face, _)| face)
                .last();
            MeshSelection::of_faces(mesh, SelectionMode::Faces, last)
        });
        session
            .operate(EditOperation::Separate(SeparateKind::Selected))
            .expect("a face");
        let document = session.document();
        assert_eq!(document.surfaces.len(), 4);
        assert_eq!((document.surfaces[3].part, document.surfaces[3].joint), (0, 1));
        let counts = |surface: usize| document.mesh(surface).expect("a surface").indices.len();
        assert_eq!([1, 3].map(counts), [3, 3]);
    }

    #[test]
    fn a_surface_is_carried_by_another_joint() {
        let mut session = session();
        session.choose(NodeSelection::only(OutlineNode::Surface(1)));
        session
            .operate(EditOperation::Attach { part: 0, joint: 0 })
            .expect("a surface");
        let document = session.document();
        assert_eq!([0, 1].map(|surface| document.surfaces[surface].joint), [1, 0]);
        let joints = |surface: usize| document.mesh(surface).expect("a surface").vertices[0].joints[0];
        assert_eq!([0, 1].map(joints), [1, 0]);
        let refused = session.operate(EditOperation::Attach { part: 1, joint: 0 });
        assert_eq!(
            refused,
            Err(EditFailure::Refused(OperationRefusal::NothingSelected))
        );
    }

    #[test]
    fn a_value_that_goes_on_changing_is_undone_at_once() {
        let mut session = session();
        for step in 1..=3 {
            session.change("colour", |state| state.document.surfaces.truncate(3 - step));
        }
        session.end_change();
        session.change("colour", |state| state.document.materials.clear());
        session.undo();
        assert_eq!(
            (
                session.document().surfaces.len(),
                session.document().materials.len()
            ),
            (0, 1)
        );
        session.undo();
        assert_eq!(session.document().surfaces.len(), 3);
        assert!(!session.can_undo());
    }

    #[test]
    fn something_that_goes_on_is_undone_at_once() {
        let mut session = session();
        session.choose(NodeSelection::only(OutlineNode::Surface(0)));
        let lift = |height: f32| EditOperation::Geometry(MeshOperation::Move(moved(Vec3::Z * height)));
        for height in [1.0, 2.0] {
            session.go_on("lift", lift(height)).expect("a surface");
        }
        assert_eq!(heights(&session)[0], 2.0);
        session.end_change();
        session.go_on("lift", lift(1.0)).expect("a surface");
        assert_eq!(heights(&session)[0], 3.0);
        session.undo();
        assert_eq!(heights(&session)[0], 2.0);
        session.undo();
        assert_eq!(heights(&session)[0], 0.0);
    }

    #[test]
    fn what_is_deleted_is_not_selected_any_more() {
        let mut session = session();
        session.enter(1, SelectionMode::Vertices).expect("a part");
        session.select(|mesh, selection| MeshSelection::all(mesh, selection.mode()));
        let delete = Delete {
            kind: DeleteKind::Vertices,
        };
        session
            .operate(EditOperation::Geometry(MeshOperation::Delete(delete)))
            .expect("some vertices");
        let (work, mesh) = session.state().mesh().expect("a geometry");
        assert!(work.selection.is_empty() && mesh.vertices.is_empty());
        assert_eq!(heights(&session)[2], f32::NEG_INFINITY);
    }
}
