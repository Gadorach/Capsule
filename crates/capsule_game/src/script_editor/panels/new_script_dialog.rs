use capsule_content::definition::DefinitionKind;
use capsule_content::definition::common::DefinitionId;
use capsule_content::layer::DefinitionKey;
use egui::{Button, Id, Key, Modal, RichText, TextEdit, Ui};

use crate::editor::identifier;
use crate::interface::InterfaceTexts;
use crate::panel_look::PanelStyle;
use crate::script_editor::catalogue::ScriptCatalogue;

/// Number of the first script whose name another one has.
const SECOND: usize = 2;
const WIDTH: f32 = 320.0;
const TITLE_SIZE: f32 = 16.0;

/// Asks what a new shared script is.
#[derive(Debug, Clone)]
pub struct NewScriptDialog {
    name: String,
    /// Whether the script that is open uses it.
    is_used: bool,
    /// Whether the name takes the keys on the next picture.
    takes_keys: bool,
}

/// What the player has said.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NewScriptAnswer {
    /// Makes the script.
    Make {
        /// Its name among the others.
        id: DefinitionId,
        /// Whether the script that is open uses it.
        is_used: bool,
    },
    /// Makes nothing.
    Leave,
}

impl Default for NewScriptDialog {
    fn default() -> Self {
        Self {
            name: String::new(),
            is_used: true,
            takes_keys: true,
        }
    }
}

impl NewScriptDialog {
    /// Draws the questions, `user` being what is open and can use it.
    pub fn show(
        &mut self,
        ui: &Ui,
        texts: &InterfaceTexts,
        catalogue: &ScriptCatalogue,
        user: Option<&DefinitionId>,
    ) -> Option<NewScriptAnswer> {
        let modal = Modal::new(Id::unique("new script")).frame(PanelStyle::frame());
        let response = modal.show(ui.ctx(), |ui| {
            ui.set_width(WIDTH);
            let title = RichText::new(texts.interface("new_script"))
                .size(TITLE_SIZE)
                .strong();
            ui.label(title);
            let name = TextEdit::singleline(&mut self.name).hint_text(texts.interface("name"));
            let name = ui.add(name.desired_width(f32::INFINITY));
            if std::mem::take(&mut self.takes_keys) {
                name.request_focus();
            }
            if let Some(user) = user {
                let title = format!("{} {user}", texts.interface("used_by"));
                ui.checkbox(&mut self.is_used, title);
            }
            let id = free_id(&self.name, catalogue);
            ui.horizontal(|ui| {
                let make = Button::new(RichText::new(texts.interface("new")).strong());
                let enters = ui.input(|input| input.key_pressed(Key::Enter));
                let makes = ui.add_enabled(id.is_some(), make).clicked() || enters;
                let leaves = ui.button(texts.interface("close")).clicked();
                if let Some(id) = &id {
                    ui.weak(id.as_str());
                }
                let made = id.filter(|_| makes).map(|id| NewScriptAnswer::Make {
                    id,
                    is_used: self.is_used && user.is_some(),
                });
                made.or(leaves.then_some(NewScriptAnswer::Leave))
            })
            .inner
        });
        let is_left = response.should_close().then_some(NewScriptAnswer::Leave);
        response.inner.or(is_left)
    }
}

/// The name of a script that no other one has, or nothing when none can be made.
fn free_id(name: &str, catalogue: &ScriptCatalogue) -> Option<DefinitionId> {
    let start = identifier(name.trim());
    if !start.contains(|letter: char| letter.is_ascii_alphanumeric()) {
        return None;
    }
    let others = (SECOND..).map(|number| format!("{start}_{number}"));
    let mut ids = std::iter::once(start.clone()).chain(others);
    ids.find_map(|id| {
        let id = id.parse::<DefinitionId>().ok()?;
        let key = DefinitionKey {
            kind: DefinitionKind::Script,
            id: id.clone(),
        };
        (!catalogue.has(&key)).then_some(id)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::script_editor::catalogue::ScriptEntry;
    use crate::script_editor::document::ScriptOwner;

    #[test]
    fn a_new_script_has_a_name_of_its_own() {
        let entry = ScriptEntry {
            key: DefinitionKey {
                kind: DefinitionKind::Script,
                id: "my_steps".parse().expect("a name"),
            },
            owner: ScriptOwner::Game,
        };
        let catalogue = ScriptCatalogue {
            groups: vec![("shared_scripts", vec![entry])],
        };
        let id = |name| free_id(name, &catalogue).map(|id| id.to_string());
        assert_eq!(id("My steps").as_deref(), Some("my_steps_2"));
        assert_eq!(id(" Other ").as_deref(), Some("other"));
        assert_eq!(id("??"), None);
    }
}
