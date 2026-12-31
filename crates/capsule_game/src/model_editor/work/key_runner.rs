use capsule_modelling::movement::{KeyEdit, KeySelection};
use capsule_modelling::session::{EditOperation, EditState};

use super::{WorkCommand, WorkTools};
use crate::model_editor::opened::OpenedModel;

impl WorkTools {
    /// Changes the keys of the movement, and tells whether it is what the command does.
    pub(super) fn change_keys(&mut self, command: WorkCommand, opened: &mut OpenedModel) -> bool {
        let edit = match command {
            WorkCommand::InsertKeys(kind) => {
                opened.hold_movement();
                let frame = opened.timeline.frame;
                opened.operate(EditOperation::InsertKeys { frame, kind });
                return true;
            }
            WorkCommand::SelectKeys { is_all } => {
                let state = opened.session.state();
                if let Some((_, movement)) = state.played() {
                    let owners = state.nodes.key_owners(&state.document, movement.owner.part());
                    let is_seen = |owner| owners.is_empty() || owners.contains(&owner);
                    let keys = KeySelection::of(&movement.animation, |key| {
                        is_all && is_seen(key.track.property.owner())
                    });
                    opened.session.choose_keys(keys);
                }
                return true;
            }
            WorkCommand::CopyKeys => {
                if let Some(copied) = opened.session.state().copied_keys() {
                    self.copied = copied;
                }
                return true;
            }
            WorkCommand::PasteKeys => {
                opened.hold_movement();
                if !self.copied.is_empty() {
                    opened.session.end_change();
                    opened
                        .session
                        .change("paste", |state| state.paste_keys(&self.copied));
                }
                return true;
            }
            WorkCommand::SpreadKeys => {
                let done = opened.session.perform(EditState::spread_keys);
                opened.follow_result(done);
                return true;
            }
            WorkCommand::DeleteKeys => KeyEdit::Delete,
            WorkCommand::Interpolate(interpolation) => KeyEdit::Interpolate(interpolation),
            WorkCommand::SmoothKeys => KeyEdit::Smooth,
            _ => return false,
        };
        opened.operate(EditOperation::EditKeys(edit));
        true
    }
}
