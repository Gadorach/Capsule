use capsule_content::layer::DefinitionKey;

use super::EditorTab;
use crate::model_editor::ModelPlace;
use crate::screen::ScreenPiece;

/// Something the editors can go to.
#[derive(Debug, Clone, PartialEq)]
pub enum EditorPlace {
    /// A page of a definition.
    Definition {
        /// The definition.
        key: DefinitionKey,
        /// Position of the page.
        page: usize,
    },
    /// The screen that is there.
    Screen {
        /// The piece that is selected, if one is.
        piece: Option<ScreenPiece>,
        /// Whether it is seen from anywhere.
        is_in_space: bool,
    },
    /// A line of a script, the first one being 0.
    Script {
        /// What has the script.
        key: DefinitionKey,
        /// Position of the line.
        line: usize,
    },
    /// A model.
    Model(ModelPlace),
}

impl EditorPlace {
    /// The editor that shows it.
    pub const fn tab(&self) -> EditorTab {
        match self {
            Self::Definition { .. } => EditorTab::Content,
            Self::Screen { .. } => EditorTab::Screens,
            Self::Script { .. } => EditorTab::Scripts,
            Self::Model(_) => EditorTab::Models,
        }
    }
}
