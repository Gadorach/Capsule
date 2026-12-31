use clap::Args;

use super::DefinitionArgument;
use crate::command::PieceArgument;
use crate::command::gesture::EditorGesture;
use crate::workshop::EditorPlace;

/// What is done in the program before its picture is saved.
#[derive(Debug, Clone, Args)]
pub struct EditorCapture {
    /// Show the editor of the models on one of them: its name, its identifier or its file, such as `pl0615.pzz:4`.
    #[arg(long, env = "CAPSULE_CAPTURE_MODEL", value_name = "MODEL")]
    pub model: Option<String>,
    /// Show the editor of the screens on the one that is there.
    #[arg(long, env = "CAPSULE_CAPTURE_EDITOR", conflicts_with = "model")]
    pub editor: bool,
    /// Show it from anywhere in this editor, instead of as the player sees it.
    #[arg(long, env = "CAPSULE_CAPTURE_SPACE", conflicts_with = "model")]
    pub space: bool,
    /// Piece to select in this editor: its file, the file in it if it is a container, and its position, such as `title.arc:3` or `gets.pzz:0:6`.
    #[arg(
        long,
        env = "CAPSULE_CAPTURE_PIECE",
        value_name = "PIECE",
        conflicts_with = "model"
    )]
    pub piece: Option<PieceArgument>,
    /// Show the editor of the content on a definition, such as `missions/mission_005`, or on one of its pages, such as `missions/mission_005:2`.
    #[arg(
        long,
        env = "CAPSULE_CAPTURE_DEFINITION",
        value_name = "DEFINITION",
        conflicts_with_all = ["model", "editor", "space", "piece"]
    )]
    pub definition: Option<DefinitionArgument>,
    /// Show the editor of the scripts on one of them, such as `screens/title`, or on one of its lines, such as `scripts/battle_end:12`.
    #[arg(
        long,
        env = "CAPSULE_CAPTURE_SCRIPT",
        value_name = "SCRIPT",
        conflicts_with_all = ["model", "editor", "space", "piece", "definition"]
    )]
    pub script: Option<DefinitionArgument>,
    /// What the player does in the program, such as `click:640,360 key:G text:5 key:Enter menu`.
    #[arg(
        long,
        env = "CAPSULE_CAPTURE_GESTURE",
        value_name = "GESTURE",
        num_args = 1..,
        value_delimiter = ' ',
        allow_hyphen_values = true
    )]
    pub gesture: Vec<EditorGesture>,
}

impl EditorCapture {
    /// Whether the picture is the one of the program after what the player does.
    pub fn is_asked(&self) -> bool {
        self.place().is_some() || !self.gesture.is_empty()
    }

    /// Where the editors are opened, if they are.
    pub fn place(&self) -> Option<EditorPlace> {
        let model = self.model.clone().map(|name| EditorPlace::Model(name.into()));
        let definition = self.definition.clone();
        let definition =
            definition.map(|DefinitionArgument { key, page }| EditorPlace::Definition { key, page });
        let script = self
            .script
            .clone()
            .map(|DefinitionArgument { key, page }| EditorPlace::Script {
                key,
                // The lines are counted from 1.
                line: page.saturating_sub(1),
            });
        let has_screen = self.editor || self.space || self.piece.is_some();
        let screen = has_screen.then(|| EditorPlace::Screen {
            piece: self.piece.clone().map(|PieceArgument(piece)| piece.into()),
            is_in_space: self.space,
        });
        model.or(screen).or(definition).or(script)
    }
}
