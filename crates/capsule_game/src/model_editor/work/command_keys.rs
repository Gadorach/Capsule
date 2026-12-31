use capsule_modelling::mesh::selection::SelectionMode;
use capsule_modelling::operation::building::ExtrudeKind;
use capsule_modelling::operation::removing::DeleteKind;
use capsule_modelling::transform::GestureKind;
use egui::{Event, Key, KeyboardShortcut, Modifiers, Ui};

use super::{WorkCommand, WorkMenu};

const PLAIN: Modifiers = Modifiers::NONE;
const SHIFT: Modifiers = Modifiers::SHIFT;
const ALT: Modifiers = Modifiers::ALT;
const COMMAND: Modifiers = Modifiers::COMMAND;
const COMMAND_SHIFT: Modifiers = Modifiers {
    shift: true,
    ..Modifiers::COMMAND
};

/// The keys of the commands that both the whole objects and the geometry have.
///
/// Those with more modifiers come first, since a key without any is taken with them too.
const COMMON: [(Modifiers, Key, WorkCommand); 15] = [
    (COMMAND_SHIFT, Key::Z, WorkCommand::Redo),
    (COMMAND, Key::Z, WorkCommand::Undo),
    (COMMAND, Key::Y, WorkCommand::Redo),
    (COMMAND, Key::I, WorkCommand::Invert),
    (ALT, Key::A, WorkCommand::SelectNone),
    (ALT, Key::Z, WorkCommand::SeeThrough),
    (SHIFT, Key::D, WorkCommand::Duplicate),
    (SHIFT, Key::A, WorkCommand::Open(WorkMenu::Add)),
    (SHIFT, Key::Tab, WorkCommand::Snap),
    (PLAIN, Key::Tab, WorkCommand::ToggleMesh),
    (PLAIN, Key::A, WorkCommand::SelectAll),
    (PLAIN, Key::B, WorkCommand::Box),
    (PLAIN, Key::G, WorkCommand::Transform(GestureKind::Move)),
    (PLAIN, Key::R, WorkCommand::Transform(GestureKind::Turn)),
    (PLAIN, Key::S, WorkCommand::Transform(GestureKind::Scale)),
];
/// The keys of the commands of the whole objects.
const OBJECTS: [(Modifiers, Key, WorkCommand); 4] = [
    (PLAIN, Key::I, WorkCommand::Open(WorkMenu::InsertKeys)),
    (COMMAND, Key::J, WorkCommand::Join),
    (PLAIN, Key::X, WorkCommand::Delete(DeleteKind::Faces)),
    (PLAIN, Key::Delete, WorkCommand::Delete(DeleteKind::Faces)),
];
/// The keys of the commands of the geometry.
const GEOMETRY: [(Modifiers, Key, WorkCommand); 22] = [
    (COMMAND, Key::R, WorkCommand::CutLoop),
    (COMMAND, Key::T, WorkCommand::Triangulate),
    (COMMAND, Key::L, WorkCommand::SelectLinked),
    (COMMAND, Key::Plus, WorkCommand::Grow),
    (COMMAND, Key::Minus, WorkCommand::Shrink),
    (COMMAND, Key::X, WorkCommand::Dissolve),
    (
        COMMAND_SHIFT,
        Key::N,
        WorkCommand::Recalculate { is_inside: true },
    ),
    (ALT, Key::J, WorkCommand::JoinTriangles),
    (SHIFT, Key::N, WorkCommand::Recalculate { is_inside: false }),
    (PLAIN, Key::Num1, WorkCommand::Mode(SelectionMode::Vertices)),
    (PLAIN, Key::Num2, WorkCommand::Mode(SelectionMode::Edges)),
    (PLAIN, Key::Num3, WorkCommand::Mode(SelectionMode::Faces)),
    (PLAIN, Key::L, WorkCommand::SelectLinkedUnder),
    (PLAIN, Key::E, WorkCommand::Extrude(ExtrudeKind::Region)),
    (PLAIN, Key::I, WorkCommand::Inset),
    (PLAIN, Key::F, WorkCommand::Fill),
    (ALT, Key::N, WorkCommand::Open(WorkMenu::Normals)),
    (PLAIN, Key::X, WorkCommand::Open(WorkMenu::Delete)),
    (PLAIN, Key::Delete, WorkCommand::Open(WorkMenu::Delete)),
    (PLAIN, Key::M, WorkCommand::Open(WorkMenu::Merge)),
    (PLAIN, Key::P, WorkCommand::Open(WorkMenu::Separate)),
    (PLAIN, Key::U, WorkCommand::Open(WorkMenu::Image)),
];
/// The keys of the commands of the keys of a movement, while the mouse is over them.
const KEYS: [(Modifiers, Key, WorkCommand); 6] = [
    (ALT, Key::A, WorkCommand::SelectKeys { is_all: false }),
    (PLAIN, Key::A, WorkCommand::SelectKeys { is_all: true }),
    (PLAIN, Key::I, WorkCommand::Open(WorkMenu::InsertKeys)),
    (PLAIN, Key::T, WorkCommand::Open(WorkMenu::Interpolation)),
    (PLAIN, Key::X, WorkCommand::DeleteKeys),
    (PLAIN, Key::Delete, WorkCommand::DeleteKeys),
];
/// What is given to the other programs when keys are copied, as nothing is pasted while they have no text.
const COPIED: &str = "Capsule";
/// The key of the choice of how far what is around follows.
const PROPORTIONAL: (Modifiers, Key, WorkCommand) = (PLAIN, Key::O, WorkCommand::Proportional);

/// The keys of a way of working, those with more modifiers first.
fn keys(is_shaping: bool) -> impl Iterator<Item = (Modifiers, Key, WorkCommand)> {
    let own = if is_shaping { &GEOMETRY[..] } else { &OBJECTS[..] };
    let mut keys: Vec<_> = own
        .iter()
        .chain(&COMMON)
        .chain([&PROPORTIONAL])
        .copied()
        .collect();
    let count = |modifiers: &Modifiers| {
        [modifiers.alt, modifiers.shift, modifiers.command]
            .into_iter()
            .filter(|is_held| *is_held)
            .count()
    };
    keys.sort_by_key(|(modifiers, ..)| std::cmp::Reverse(count(modifiers)));
    keys.into_iter()
}

/// The command whose key has just been pressed.
pub(super) fn asked_command(ui: &Ui, is_shaping: bool) -> Option<WorkCommand> {
    // The interface makes something else of the keys that cut a text.
    let has_cut = ui.input_mut(|input| {
        let count = input.events.len();
        input.events.retain(|event| !matches!(event, Event::Cut));
        input.events.len() < count
    });
    if has_cut && is_shaping {
        return Some(WorkCommand::Dissolve);
    }
    keys(is_shaping).find_map(|(modifiers, key, command)| {
        ui.input_mut(|input| input.consume_key(modifiers, key))
            .then_some(command)
    })
}

/// The command of the keys of a movement whose key has just been pressed.
pub fn asked_key_command(ui: &Ui) -> Option<WorkCommand> {
    // The interface makes something else of the keys that copy and paste a text.
    let copied = ui.input_mut(|input| {
        let position = input
            .events
            .iter()
            .position(|event| matches!(event, Event::Copy | Event::Paste(_)))?;
        Some(input.events.remove(position))
    });
    match copied {
        Some(Event::Copy) => {
            ui.copy_text(COPIED.to_owned());
            return Some(WorkCommand::CopyKeys);
        }
        Some(_) => return Some(WorkCommand::PasteKeys),
        None => {}
    }
    KEYS.into_iter().find_map(|(modifiers, key, command)| {
        ui.input_mut(|input| input.consume_key(modifiers, key))
            .then_some(command)
    })
}

/// The key of a command, as a menu shows it.
pub(super) fn shortcut(ui: &Ui, is_shaping: bool, command: WorkCommand) -> Option<String> {
    let text = [
        (COMMAND, Key::C, WorkCommand::CopyKeys),
        (COMMAND, Key::V, WorkCommand::PasteKeys),
    ];
    let mut keys = keys(is_shaping).chain(KEYS).chain(text);
    let (modifiers, key, _) = keys.find(|(.., own)| *own == command)?;
    Some(ui.ctx().format_shortcut(&KeyboardShortcut::new(modifiers, key)))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    #[test]
    fn a_key_does_a_single_thing() {
        for is_shaping in [false, true] {
            let mut seen = BTreeSet::new();
            for (modifiers, key, command) in keys(is_shaping) {
                let held = (modifiers.alt, modifiers.shift, modifiers.command);
                assert!(seen.insert((held, key.name())), "{command:?}");
            }
        }
    }

    #[test]
    fn keys_with_modifiers_are_looked_for_first() {
        let held = keys(true)
            .map(|(modifiers, ..)| !modifiers.is_none())
            .collect::<Vec<_>>();
        assert!(held.is_sorted_by(|first, second| first >= second));
    }
}
