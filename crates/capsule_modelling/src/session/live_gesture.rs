use glam::{Quat, Vec2, Vec3};

use super::gesture_subject::GestureSubject;
use super::{EditMode, EditOperation, EditState, GestureEffect};
use crate::operation::building::{Duplicate, Extrude, Inset};
use crate::operation::cutting::LoopCut;
use crate::operation::{MeshOperation, MoveVertices};
use crate::outline::OutlineNode;
use crate::skeleton::JointReach;
use crate::transform::{GestureConstraint, GestureKind, GestureView, TransformGesture};

/// A gesture of the mouse that is being done to what is selected.
#[derive(Debug, Clone, PartialEq)]
pub struct LiveGesture {
    /// What the mouse has done.
    pub gesture: TransformGesture,
    /// How far around what is selected the rest follows, or nothing when it stays.
    pub reach: Option<f32>,
    /// What the joints take with them.
    pub joint_reach: JointReach,
    effect: GestureEffect,
    /// The ends of the edge a cut goes along.
    line: [Vec3; 2],
    subject: GestureSubject,
    /// The frame of the movement in which the joints move, or nothing when they move at rest.
    frame: Option<f32>,
    /// The axes of the joint that is chosen last.
    own_axes: Option<Quat>,
}

impl LiveGesture {
    /// Starts a gesture on what is selected, if anything is.
    ///
    /// What is extruded goes the way its faces look until the player chooses another axis.
    #[must_use]
    pub fn new(state: &EditState, effect: GestureEffect, kind: GestureKind, mouse: Vec2) -> Option<Self> {
        let subject = if state.is_on_joints() && effect == GestureEffect::Transform {
            GestureSubject::Joints
        } else if state.mode == EditMode::Objects {
            GestureSubject::Surfaces
        } else {
            GestureSubject::Geometry
        };
        let mut line = [Vec3::ZERO; 2];
        let mut axes = None;
        let pivot = match effect {
            GestureEffect::Slide(cut) => {
                let (work, mesh) = state.mesh()?;
                let placement = state.placement(work.part);
                line = cut
                    .edge
                    .ends()
                    .map(|end| placement.transform_point3(mesh.place(end)));
                Some(line[0].midpoint(line[1]))
            }
            GestureEffect::Extrude(_) => {
                let (work, mesh) = state.mesh()?;
                let direction = Extrude::direction(mesh, &work.selection);
                let placement = state.placement(work.part);
                let direction = direction.map(|direction| placement.transform_vector3(direction));
                axes = direction.map(|direction| Quat::from_rotation_arc(Vec3::Z, direction.normalize()));
                state.pivot()
            }
            GestureEffect::Transform | GestureEffect::Duplicate | GestureEffect::Inset { .. } => {
                state.pivot()
            }
        };
        let mut gesture = TransformGesture::new(kind, pivot?, mouse);
        if let Some(axes) = axes {
            gesture.axes = axes;
            gesture.constraint = GestureConstraint::Axis(2);
        }
        Some(Self {
            gesture,
            reach: None,
            joint_reach: JointReach::default(),
            effect,
            line,
            subject,
            frame: state.played().map(|_| state.frame),
            own_axes: own_axes(state).filter(|_| subject == GestureSubject::Joints),
        })
    }

    /// Keeps the gesture to an axis of the model, or to the two others, then to those of the joint that moves, then
    /// leaves it free.
    pub fn constrain(&mut self, constraint: GestureConstraint) {
        let is_same = self.gesture.constraint == constraint;
        let is_on_model = self.gesture.axes == Quat::IDENTITY;
        let (axes, constraint) = match self.own_axes {
            Some(own) if is_same && is_on_model => (own, constraint),
            _ if is_same && (!is_on_model || self.own_axes.is_none()) => {
                (Quat::IDENTITY, GestureConstraint::Free)
            }
            _ => (Quat::IDENTITY, constraint),
        };
        self.gesture.axes = axes;
        self.gesture.constraint = constraint;
    }

    /// What it does.
    #[must_use]
    pub const fn effect(&self) -> GestureEffect {
        self.effect
    }

    /// What it has done until now.
    #[must_use]
    pub fn operation(&self, view: &GestureView) -> EditOperation {
        let moved = || MoveVertices {
            kind: self.gesture.kind,
            step: self.gesture.step(view),
            reach: self.reach,
        };
        EditOperation::Geometry(match self.effect {
            GestureEffect::Transform if self.subject == GestureSubject::Joints => {
                let (kind, step) = (self.gesture.kind, self.gesture.step(view));
                return match self.frame {
                    Some(frame) => EditOperation::PoseJoints { kind, frame, step },
                    None => EditOperation::MoveJoints {
                        kind,
                        step,
                        reach: self.joint_reach,
                    },
                };
            }
            GestureEffect::Transform => MeshOperation::Move(moved()),
            GestureEffect::Extrude(extrude) => MeshOperation::Extrude(extrude, moved()),
            GestureEffect::Duplicate if self.subject == GestureSubject::Surfaces => {
                return EditOperation::DuplicateSurfaces(moved());
            }
            GestureEffect::Duplicate => MeshOperation::Duplicate(Duplicate, moved()),
            GestureEffect::Inset { is_each_face } => MeshOperation::Inset(Inset {
                thickness: self.gesture.approach(view).max(0.0),
                depth: 0.0,
                is_each_face,
            }),
            GestureEffect::Slide(cut) => MeshOperation::CutLoop(LoopCut {
                // The whole edge goes from -1 to 1.
                slide: (self.gesture.along(view, self.line) * 2.0).clamp(-1.0, 1.0),
                ..cut
            }),
        })
    }
}

/// The axes of the joint that is chosen last, in the whole model.
fn own_axes(state: &EditState) -> Option<Quat> {
    let Some(OutlineNode::Joint { part, joint }) = state.nodes.active() else {
        return None;
    };
    let (_, turn, _) = state.joint_place(part, joint)?.to_scale_rotation_translation();
    turn.is_finite().then(|| turn.normalize())
}

#[cfg(test)]
mod tests {
    use std::f32::consts::FRAC_PI_2;
    use std::sync::Arc;

    use glam::Mat4;

    use super::*;
    use crate::document::testing::two_parts;
    use crate::mesh::selection::{MeshSelection, SelectionMode};
    use crate::outline::{NodeSelection, OutlineNode};
    use crate::session::EditSession;
    use crate::view::ViewSpace;

    /// A flat view of 200 by 200 points that looks at the origin from Z, with 10 points for a length of 1.
    fn view(mouse: Vec2) -> GestureView {
        let matrix = Mat4::from_translation(Vec3::Z * 0.5) * Mat4::from_scale(Vec3::new(0.1, 0.1, 0.01));
        GestureView {
            space: ViewSpace::new(matrix, Vec2::ZERO, Vec2::splat(200.0)),
            forward: Vec3::NEG_Z,
            mouse,
            snaps: false,
            step: 1.0,
        }
    }

    const START: Vec2 = Vec2::new(150.0, 100.0);

    #[test]
    fn nothing_starts_without_a_selection() {
        let state = EditSession::new(two_parts(), Arc::default()).state().clone();
        assert_eq!(
            LiveGesture::new(&state, GestureEffect::Transform, GestureKind::Move, START),
            None
        );
    }

    #[test]
    fn a_surface_follows_the_mouse() {
        let mut session = EditSession::new(two_parts(), Arc::default());
        session.choose(NodeSelection::only(OutlineNode::Surface(2)));
        let gesture = LiveGesture::new(
            session.state(),
            GestureEffect::Transform,
            GestureKind::Move,
            START,
        );
        let mut gesture = gesture.expect("a surface");
        assert_eq!(gesture.gesture.pivot(), Vec3::new(0.5, 0.5, 0.0));
        session.start(gesture.operation(&view(START))).expect("a surface");
        let there = view(START + Vec2::X * 30.0);
        gesture.gesture.follow(&there, false);
        session.adjust(gesture.operation(&there)).expect("a surface");
        session.confirm();
        let mesh = session.document().mesh(2).expect("a surface");
        assert!(
            mesh.vertices
                .iter()
                .all(|vertex| (2.99..=4.01).contains(&vertex.position.x))
        );
    }

    #[test]
    fn what_is_extruded_goes_the_way_it_looks_until_an_axis_is_chosen() {
        let mut session = EditSession::new(two_parts(), Arc::default());
        session.enter(1, SelectionMode::Faces).expect("a part");
        session.select(|mesh, selection| MeshSelection::all(mesh, selection.mode()));
        let effect = GestureEffect::Extrude(Extrude::default());
        let gesture = LiveGesture::new(session.state(), effect, GestureKind::Move, START);
        let mut gesture = gesture.expect("some faces");
        gesture.gesture.number.write('2');
        let translation = |gesture: &LiveGesture| match gesture.operation(&view(START)) {
            EditOperation::Geometry(MeshOperation::Extrude(_, moved)) => moved.step.translation,
            other => panic!("{other:?}"),
        };
        assert!(translation(&gesture).abs_diff_eq(Vec3::Z * 2.0, 1e-5));
        gesture.constrain(GestureConstraint::Axis(0));
        assert_eq!(translation(&gesture), Vec3::X * 2.0);
        gesture.constrain(GestureConstraint::Axis(0));
        assert_eq!(gesture.gesture.constraint, GestureConstraint::Free);
    }

    #[test]
    fn a_joint_goes_along_the_axes_of_the_model_then_along_its_own() {
        let mut document = two_parts();
        Arc::make_mut(&mut document.parts[0]).joints[1].joint.rotation = Vec3::Z * FRAC_PI_2;
        let mut session = EditSession::new(document, Arc::default());
        session.choose(NodeSelection::only(OutlineNode::Joint { part: 0, joint: 1 }));
        let gesture = LiveGesture::new(
            session.state(),
            GestureEffect::Transform,
            GestureKind::Move,
            START,
        );
        let mut gesture = gesture.expect("a joint");
        assert_eq!(gesture.gesture.pivot(), Vec3::Y);
        gesture.gesture.number.write('2');
        let translation = |gesture: &LiveGesture| match gesture.operation(&view(START)) {
            EditOperation::MoveJoints { step, .. } => step.translation,
            other => panic!("{other:?}"),
        };
        for expected in [Vec3::X * 2.0, Vec3::Y * 2.0] {
            gesture.constrain(GestureConstraint::Axis(0));
            assert!(translation(&gesture).abs_diff_eq(expected, 1e-5));
        }
        gesture.constrain(GestureConstraint::Axis(0));
        assert_eq!(gesture.gesture.constraint, GestureConstraint::Free);
    }
}
