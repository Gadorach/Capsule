use capsule_content::definition::common::DefinitionId;
use capsule_content::definition::contents::ScreenPreview;
use rhai::Map;

use super::{EditorError, EditorQuestion};

/// What the editor needs from what shows it.
#[derive(Debug, Clone)]
pub enum EditorRequest {
    /// Let the player choose a file or a folder.
    Ask(EditorQuestion),
    /// Go to another screen, the editor staying there.
    Show(NextScreen),
    /// Leave the editor, nothing being lost.
    Close,
}

/// Another screen to edit.
#[derive(Debug, Clone)]
pub struct NextScreen {
    /// The screen.
    pub screen: DefinitionId,
    /// What it is given.
    pub arguments: Map,
    /// The mod that has something the game has not read, which is on from then on, if there is one.
    pub ahead: Option<DefinitionId>,
}

impl NextScreen {
    /// A screen that is opened alone, the game knowing everything.
    ///
    /// # Errors
    /// Fails when a script cannot read what the screen is given.
    pub fn new(screen: DefinitionId, preview: &ScreenPreview) -> Result<Self, EditorError> {
        let arguments = rhai::serde::to_dynamic(&preview.arguments);
        match arguments {
            Ok(arguments) => Ok(Self {
                screen,
                arguments: arguments.try_cast().unwrap_or_default(),
                ahead: None,
            }),
            Err(source) => Err(EditorError::Arguments { screen, source }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_screen_is_given_what_it_needs() {
        let preview: ScreenPreview =
            toml::from_str("arguments = { page = \"main\", limit = 3 }").expect("a preview");
        let next = NextScreen::new("garage".parse().expect("a name"), &preview).expect("arguments");
        assert_eq!(
            next.arguments["page"].clone().into_string().as_deref(),
            Ok("main")
        );
        assert_eq!(next.arguments["limit"].as_int(), Ok(3));
        assert_eq!(next.ahead, None);
    }
}
