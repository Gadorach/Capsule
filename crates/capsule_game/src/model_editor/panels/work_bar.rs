use capsule_modelling::mesh::selection::SelectionMode;
use capsule_modelling::skeleton::JointReach;
use egui::scroll_area::ScrollBarVisibility;
use egui::{ScrollArea, Ui};

use super::BarWidth;
use crate::interface::InterfaceTexts;
use crate::model_editor::opened::OpenedModel;
use crate::model_editor::work::{MenuSubject, WorkCommand, WorkMenu, WorkTools, show_entries};
use crate::panel_look::Icon;

/// Signs of what can be selected.
const MODES: [(SelectionMode, Icon); 3] = [
    (SelectionMode::Vertices, Icon::Vertices),
    (SelectionMode::Edges, Icon::Edges),
    (SelectionMode::Faces, Icon::Faces),
];

/// Number of buttons that undo and redo.
const TURNS: u8 = 2;

/// What changes the model: what the player works on, the menus and the choices of the tools.
#[derive(Debug, Clone, Copy)]
pub struct WorkBar<'a> {
    /// The texts.
    pub texts: &'a InterfaceTexts,
}

impl WorkBar<'_> {
    /// Draws the bar, and tells what the player asks for.
    pub fn show(&self, ui: &mut Ui, opened: &OpenedModel, tools: &WorkTools) -> Option<WorkCommand> {
        let texts = self.texts;
        let subject = MenuSubject::of(opened);
        let is_shaping = subject.is_shaping;
        let mut asked = None;
        let mut ask = |is_clicked: bool, command: WorkCommand| {
            if is_clicked {
                asked = Some(command);
            }
        };
        let modes = [("object", !is_shaping), ("edit_mesh", is_shaping)];
        let menus = [WorkMenu::Select, WorkMenu::Add, WorkMenu::Change];
        let mut choices = vec![(tools.snaps, Icon::Snap, WorkCommand::Snap)];
        if is_shaping {
            choices.extend([
                (tools.sees_through, Icon::SeeThrough, WorkCommand::SeeThrough),
                (
                    tools.is_proportional,
                    Icon::Proportional,
                    WorkCommand::Proportional,
                ),
            ]);
        } else if opened.session.state().is_on_joints() {
            let is_alone = tools.joint_reach == JointReach::Alone;
            choices.push((is_alone, Icon::Alone, WorkCommand::JointAlone));
        }
        let titles = modes.iter().map(|(title, _)| *title);
        let titles = titles.chain(menus.map(|menu| WorkCommand::Open(menu).title()));
        let titles = titles.chain(choices.iter().map(|(_, _, command)| command.title()));
        let width = BarWidth::new(ui).with_titles(ui, titles.map(|title| texts.interface(title)));
        let width = if is_shaping {
            width.with_icons(TURNS + MODES.len() as u8).with_separators(4)
        } else {
            width.with_icons(TURNS).with_separators(3)
        };
        let is_narrow = width.total > ui.available_width();
        // The bar still goes on past the narrowest windows.
        let list = ScrollArea::horizontal().scroll_bar_visibility(ScrollBarVisibility::AlwaysHidden);
        list.show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                for (title, is_on) in modes {
                    let is_clicked = ui.selectable_label(is_on, texts.interface(title)).clicked();
                    ask(is_clicked && !is_on, WorkCommand::ToggleMesh);
                }
                if is_shaping {
                    ui.separator();
                    let mode = opened
                        .session
                        .state()
                        .mesh()
                        .map(|(work, _)| work.selection.mode());
                    for (own, sign) in MODES {
                        let command = WorkCommand::Mode(own);
                        let response = sign.choice(ui, mode == Some(own));
                        let response = response.on_hover_text(texts.interface(command.title()));
                        ask(response.clicked(), command);
                    }
                }
                ui.separator();
                for menu in menus {
                    let title = texts.interface(WorkCommand::Open(menu).title());
                    let chosen = ui.menu_button(title, |ui| show_entries(ui, texts, menu, subject));
                    if let Some(command) = chosen.inner.flatten() {
                        ask(true, command);
                    }
                }
                ui.separator();
                let session = &opened.session;
                let turns = [
                    (session.can_undo(), Icon::Undo, WorkCommand::Undo),
                    (session.can_redo(), Icon::Redo, WorkCommand::Redo),
                ];
                for (is_possible, sign, command) in turns {
                    let response = ui.add_enabled_ui(is_possible, |ui| sign.button(ui)).inner;
                    let response = response.on_hover_text(texts.interface(command.title()));
                    ask(response.clicked(), command);
                }
                ui.separator();
                for (is_on, sign, command) in choices {
                    let title = texts.interface(command.title());
                    let response = if is_narrow {
                        sign.choice(ui, is_on).on_hover_text(title)
                    } else {
                        ui.selectable_label(is_on, title)
                    };
                    ask(response.clicked(), command);
                }
            });
        });
        asked
    }
}
