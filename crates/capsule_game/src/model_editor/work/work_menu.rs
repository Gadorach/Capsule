use capsule_model::animation::{ChannelKind, Interpolation};
use capsule_model::scene::MaterialProperty;
use capsule_modelling::movement::KeyKind;
use capsule_modelling::operation::adding::ShapeKind;
use capsule_modelling::operation::building::ExtrudeKind;
use capsule_modelling::operation::removing::{DeleteKind, MergeKind};
use capsule_modelling::session::SeparateKind;
use capsule_modelling::transform::GestureKind;
use egui::{Button, RichText, Ui};

use super::command_keys::shortcut;
use super::{MenuSubject, WorkCommand};
use crate::interface::InterfaceTexts;

/// A list of commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkMenu {
    /// What to select.
    Select,
    /// What to add.
    Add,
    /// What to do to the objects or to the geometry.
    Change,
    /// What to take away.
    Delete,
    /// Where vertices become one.
    Merge,
    /// What becomes a surface of its own.
    Separate,
    /// Where faces look, and how they are lit.
    Normals,
    /// How the image is put.
    Image,
    /// What the movement keeps of the joints and of the materials.
    InsertKeys,
    /// How the values go from a key to the next one.
    Interpolation,
    /// What to do to the keys.
    Keys,
}

const SELECT: [Option<WorkCommand>; 8] = [
    Some(WorkCommand::SelectAll),
    Some(WorkCommand::SelectNone),
    Some(WorkCommand::Invert),
    Some(WorkCommand::Box),
    None,
    Some(WorkCommand::SelectLinked),
    Some(WorkCommand::Grow),
    Some(WorkCommand::Shrink),
];
const SELECT_OBJECTS: usize = 4;
const CHANGE_OBJECTS: [Option<WorkCommand>; 8] = [
    Some(WorkCommand::Transform(GestureKind::Move)),
    Some(WorkCommand::Transform(GestureKind::Turn)),
    Some(WorkCommand::Transform(GestureKind::Scale)),
    None,
    Some(WorkCommand::Duplicate),
    Some(WorkCommand::Join),
    None,
    Some(WorkCommand::Delete(DeleteKind::Faces)),
];
const CHANGE_GEOMETRY: [Option<WorkCommand>; 25] = [
    Some(WorkCommand::Transform(GestureKind::Move)),
    Some(WorkCommand::Transform(GestureKind::Turn)),
    Some(WorkCommand::Transform(GestureKind::Scale)),
    None,
    Some(WorkCommand::Extrude(ExtrudeKind::Region)),
    Some(WorkCommand::Extrude(ExtrudeKind::EachFace)),
    Some(WorkCommand::Inset),
    Some(WorkCommand::CutLoop),
    Some(WorkCommand::Subdivide),
    Some(WorkCommand::Duplicate),
    None,
    Some(WorkCommand::Fill),
    Some(WorkCommand::Bridge),
    Some(WorkCommand::Triangulate),
    Some(WorkCommand::JoinTriangles),
    Some(WorkCommand::Dissolve),
    None,
    Some(WorkCommand::Open(WorkMenu::Merge)),
    Some(WorkCommand::Open(WorkMenu::Separate)),
    Some(WorkCommand::Open(WorkMenu::Normals)),
    Some(WorkCommand::Open(WorkMenu::Image)),
    Some(WorkCommand::Assign),
    Some(WorkCommand::SmoothWeights),
    None,
    Some(WorkCommand::Open(WorkMenu::Delete)),
];
const KEYS: [Option<WorkCommand>; 11] = [
    Some(WorkCommand::Open(WorkMenu::InsertKeys)),
    Some(WorkCommand::Open(WorkMenu::Interpolation)),
    None,
    Some(WorkCommand::CopyKeys),
    Some(WorkCommand::PasteKeys),
    Some(WorkCommand::SpreadKeys),
    None,
    Some(WorkCommand::SelectKeys { is_all: true }),
    Some(WorkCommand::SelectKeys { is_all: false }),
    None,
    Some(WorkCommand::DeleteKeys),
];
/// Distance under which vertices become one when nothing else is chosen.
const MERGE_DISTANCE: f32 = 0.01;

/// The commands of a menu, a line being drawn where there is none.
fn menu_entries(menu: WorkMenu, subject: MenuSubject) -> Vec<Option<WorkCommand>> {
    let is_shaping = subject.is_shaping;
    let entries = |commands: &[WorkCommand]| commands.iter().copied().map(Some).collect::<Vec<_>>();
    match menu {
        WorkMenu::Select if is_shaping => SELECT.into(),
        WorkMenu::Select => SELECT[..SELECT_OBJECTS].into(),
        WorkMenu::Change if is_shaping => CHANGE_GEOMETRY.into(),
        WorkMenu::Change => CHANGE_OBJECTS.into(),
        WorkMenu::Add => {
            let mut added = entries(&ShapeKind::ALL.map(WorkCommand::Add));
            if !is_shaping {
                added.extend([None, Some(WorkCommand::AddJoint)]);
            }
            added
        }
        WorkMenu::Delete => entries(&DeleteKind::ALL.map(WorkCommand::Delete)),
        WorkMenu::Merge => {
            let distance = MergeKind::Distance(MERGE_DISTANCE);
            entries(&[MergeKind::Centre, MergeKind::Last, MergeKind::Each, distance].map(WorkCommand::Merge))
        }
        WorkMenu::Separate => {
            entries(&[SeparateKind::Selected, SeparateKind::Pieces].map(WorkCommand::Separate))
        }
        WorkMenu::Normals => entries(&[
            WorkCommand::Recalculate { is_inside: false },
            WorkCommand::Recalculate { is_inside: true },
            WorkCommand::Flip,
            WorkCommand::ShadeSmooth,
            WorkCommand::ShadeFlat,
        ]),
        WorkMenu::Image => entries(&[
            WorkCommand::ProjectView,
            WorkCommand::ProjectBox,
            WorkCommand::ProjectFill,
            WorkCommand::ProjectPieces,
        ]),
        WorkMenu::InsertKeys => {
            let mut kinds = vec![KeyKind::All];
            if subject.has_joints {
                kinds.extend(ChannelKind::ALL.map(KeyKind::Joint));
            }
            if subject.has_materials {
                kinds.extend(MaterialProperty::OWN.map(KeyKind::Material));
            }
            let commands: Vec<_> = kinds.into_iter().map(WorkCommand::InsertKeys).collect();
            entries(&commands)
        }
        WorkMenu::Interpolation => entries(&[
            WorkCommand::Interpolate(Interpolation::Hold),
            WorkCommand::Interpolate(Interpolation::Linear),
            WorkCommand::Interpolate(Interpolation::Curve),
            WorkCommand::SmoothKeys,
        ]),
        WorkMenu::Keys => KEYS.into(),
    }
}

/// Lists the commands of a menu, and tells which one is clicked.
pub fn show_entries(
    ui: &mut Ui,
    texts: &InterfaceTexts,
    menu: WorkMenu,
    subject: MenuSubject,
) -> Option<WorkCommand> {
    let mut asked = None;
    for entry in menu_entries(menu, subject) {
        let Some(command) = entry else {
            ui.separator();
            continue;
        };
        if let WorkCommand::Open(inner) = command {
            ui.menu_button(texts.interface(command.title()), |ui| {
                asked = asked.or(show_entries(ui, texts, inner, subject));
            });
            continue;
        }
        let mut button = Button::new(texts.interface(command.title()));
        if let Some(keys) = shortcut(ui, subject.is_shaping, command) {
            button = button.shortcut_text(RichText::new(keys).weak());
        }
        if ui.add(button).clicked() {
            asked = Some(command);
        }
    }
    asked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_menu_leads_to_commands_with_a_name() {
        let menus = [
            WorkMenu::Select,
            WorkMenu::Add,
            WorkMenu::Change,
            WorkMenu::Delete,
            WorkMenu::Merge,
            WorkMenu::Separate,
            WorkMenu::Normals,
            WorkMenu::Image,
            WorkMenu::InsertKeys,
            WorkMenu::Interpolation,
            WorkMenu::Keys,
        ];
        for menu in menus {
            for (is_shaping, has_materials) in [(false, false), (true, false), (false, true)] {
                let subject = MenuSubject {
                    is_shaping,
                    has_joints: true,
                    has_materials,
                };
                let commands: Vec<_> = menu_entries(menu, subject).into_iter().flatten().collect();
                assert!(commands.len() >= 2, "{menu:?}");
                let titles: std::collections::BTreeSet<_> =
                    commands.iter().map(|command| command.title()).collect();
                assert_eq!(titles.len(), commands.len(), "{menu:?}");
            }
        }
    }
}
