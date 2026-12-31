use capsule_content::definition::DefinitionKind;
use egui::{Button, RichText, ScrollArea, Ui};

use crate::interface::InterfaceTexts;
use crate::script_editor::document::ScriptDocument;

/// What is before the name of a script that is not saved.
const UNSAVED: &str = "\u{25cf} ";
const CLOSE: &str = "\u{d7}";

/// The scripts that are open.
#[derive(Debug, Clone, Copy)]
pub struct TabBar<'a> {
    /// The texts of the editor.
    pub texts: &'a InterfaceTexts,
    /// The scripts.
    pub documents: &'a [ScriptDocument],
    /// Position of the one that is shown.
    pub current: usize,
}

/// What the player does with the scripts that are open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabRequest {
    /// Show one of them.
    Show(usize),
    /// Close one of them.
    Close(usize),
}

impl TabBar<'_> {
    /// Draws the names of the scripts.
    pub fn show(&self, ui: &mut Ui) -> Option<TabRequest> {
        let mut request = None;
        let area = ScrollArea::horizontal()
            .auto_shrink([false, true])
            .id_salt("tabs");
        area.show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                for (position, document) in self.documents.iter().enumerate() {
                    let is_shown = position == self.current;
                    let mark = if document.is_saved() { "" } else { UNSAVED };
                    let mut name = RichText::new(format!("{mark}{}", document.key.id));
                    if document.fault.is_some() && !is_shown {
                        name = name.color(ui.visuals().error_fg_color);
                    }
                    let kind = match document.key.kind {
                        DefinitionKind::Screen => "screen",
                        DefinitionKind::Mind => "minds",
                        _ => "shared_script",
                    };
                    let tab = ui.add(Button::selectable(is_shown, name));
                    let tab = tab.on_hover_text(self.texts.interface(kind));
                    if tab.clicked() {
                        request = Some(TabRequest::Show(position));
                    }
                    let close = ui.add(Button::new(CLOSE).frame(false));
                    if close.clicked() || tab.middle_clicked() {
                        request = Some(TabRequest::Close(position));
                    }
                    ui.separator();
                }
            });
        });
        request
    }
}
