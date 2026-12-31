use capsule_modelling::operation::OperationRefusal;
use capsule_modelling::session::EditFailure;
use egui::{Rect, Ui};

use crate::free_view::{ViewText, show_view_text};
use crate::interface::InterfaceTexts;
use crate::model_editor::opened::Notice;

/// Writes the values of the gesture being done over the view, or what has come of the last command.
pub(super) fn show_status(
    ui: &Ui,
    rect: Rect,
    texts: &InterfaceTexts,
    status: Option<&str>,
    notice: Option<&Notice>,
) {
    let text = match (status, notice) {
        (Some(status), _) => ViewText::Status(status),
        (None, Some(Notice::Refused(refusal))) => ViewText::Refusal(texts.interface(refusal_title(*refusal))),
        (None, Some(Notice::Failed(failure))) => ViewText::Refusal(failure),
        (None, None) => return,
    };
    show_view_text(ui, rect, text);
}

/// Name of the text of why something cannot be done.
const fn refusal_title(refusal: EditFailure) -> &'static str {
    let EditFailure::Refused(refusal) = refusal else {
        return "refused_geometry";
    };
    match refusal {
        OperationRefusal::NoFace => "refused_faces",
        OperationRefusal::NoEdge => "refused_edges",
        OperationRefusal::NoRing => "refused_ring",
        OperationRefusal::NoNewFace => "refused_new_face",
        OperationRefusal::NotTwoLines => "refused_lines",
        OperationRefusal::NoActiveVertex => "refused_vertex",
        OperationRefusal::FirstJoint => "refused_first_joint",
        OperationRefusal::WrongParent => "refused_parent",
        OperationRefusal::NoKey => "refused_key",
        OperationRefusal::NoMovement => "refused_movement",
        OperationRefusal::JointsOnly => "refused_joints_only",
        OperationRefusal::EmptyFile => "refused_file",
        _ => "refused_selection",
    }
}
