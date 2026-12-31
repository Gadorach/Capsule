use capsule_content::definition::common::DefinitionId;
use capsule_script::link::LinkError;
use capsule_simulation::battle::BattleError;
use rhai::EvalAltResult;
use thiserror::Error;

use crate::board::added::ContentsError;

/// Why a screen cannot be played.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum PlayerError {
    /// No content gives this screen.
    #[error("the screen `{screen}` does not exist")]
    UnknownScreen {
        /// The screen.
        screen: DefinitionId,
    },
    /// The script cannot be used.
    #[error("the script of the screen `{screen}` cannot be used")]
    InvalidScript {
        /// The screen.
        screen: DefinitionId,
        /// The failure.
        #[source]
        source: LinkError,
    },
    /// No content gives the colours of the letters.
    #[error("the screen `{screen}` uses the palette `{palette}`, which does not exist")]
    UnknownPalette {
        /// The screen.
        screen: DefinitionId,
        /// The palette.
        palette: DefinitionId,
    },
    /// The values cannot be given to the script.
    #[error("the values of the screen `{screen}` cannot be given to its script")]
    Values {
        /// The screen.
        screen: DefinitionId,
        /// The failure.
        #[source]
        source: Box<EvalAltResult>,
    },
    /// What the screen has besides its script cannot be shown.
    #[error("the contents of the screen `{screen}` cannot be shown")]
    Contents {
        /// The screen.
        screen: DefinitionId,
        /// The failure.
        #[source]
        source: ContentsError,
    },
    /// What the screen has besides its script cannot be given to it.
    #[error("the contents of the screen `{screen}` cannot be given to its script")]
    ToldContents {
        /// The screen.
        screen: DefinitionId,
        /// The failure.
        #[source]
        source: Box<EvalAltResult>,
    },
    /// The script fails.
    #[error("the script of the screen `{screen}` fails")]
    Script {
        /// The screen.
        screen: DefinitionId,
        /// The function that was called.
        function: &'static str,
        /// The failure.
        #[source]
        source: Box<EvalAltResult>,
    },
    /// A borg it shows cannot go on.
    #[error("a borg of the screen `{screen}` fails")]
    Borg {
        /// The screen.
        screen: DefinitionId,
        /// The failure.
        #[source]
        source: Box<BattleError>,
    },
}
