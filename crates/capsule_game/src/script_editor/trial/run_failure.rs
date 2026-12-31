use anyhow::Error;
use capsule_content::definition::DefinitionKind;
use capsule_content::definition::common::DefinitionId;
use capsule_content::layer::DefinitionKey;
use capsule_screen::player::PlayerError;
use capsule_script::fault::ScriptFault;
use capsule_script::link::LinkError;

use super::FailureStep;
use crate::activity::ActivityError;
use crate::script_editor::document::ScriptPlace;
use crate::script_editor::knowledge::{KnownScripts, ScriptKnowledge};

/// Why the scripts that were tried have stopped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunFailure {
    /// What is wrong.
    pub message: String,
    /// The places the scripts went through, the last one being where they fail.
    pub steps: Vec<FailureStep>,
}

impl RunFailure {
    /// Tells why the game cannot go on, and where when a script is the reason.
    pub fn of(error: &Error, scripts: &KnownScripts, knowledge: &mut ScriptKnowledge) -> Self {
        let failure = match error.downcast_ref::<ActivityError>() {
            Some(ActivityError::Screen(error)) => of_screen(error, scripts, knowledge),
            _ => None,
        };
        failure.unwrap_or_else(|| Self {
            message: format!("{error:#}"),
            steps: Vec::new(),
        })
    }

    /// Where the scripts fail.
    pub fn place(&self) -> Option<&ScriptPlace> {
        self.steps.last().map(|step| &step.place)
    }
}

fn of_screen(
    error: &PlayerError,
    scripts: &KnownScripts,
    knowledge: &mut ScriptKnowledge,
) -> Option<RunFailure> {
    let key = |kind, id: &DefinitionId| DefinitionKey { kind, id: id.clone() };
    match error {
        PlayerError::Script {
            screen,
            function,
            source,
        } => {
            let fault = ScriptFault::of_run(function, source);
            let screen = key(DefinitionKind::Screen, screen);
            let family = knowledge.family(scripts, &screen);
            let places = family.places(&fault.steps);
            let steps = fault.steps.iter().zip(places).map(|(step, shared)| FailureStep {
                function: step.function.clone(),
                place: ScriptPlace {
                    key: shared.map_or_else(|| screen.clone(), |shared| key(DefinitionKind::Script, shared)),
                    letter: Some([step.line, step.column]),
                },
            });
            Some(RunFailure {
                steps: steps.collect(),
                message: fault.message,
            })
        }
        PlayerError::InvalidScript { screen, source } => {
            let (key, source) = match source {
                LinkError::InvalidSharedScript { script, source } => {
                    (key(DefinitionKind::Script, script), source)
                }
                LinkError::InvalidScript { source } => (key(DefinitionKind::Screen, screen), source),
                _ => return None,
            };
            let fault = ScriptFault::of_text(source);
            let steps = fault.steps.iter().map(|step| FailureStep {
                function: None,
                place: ScriptPlace {
                    key: key.clone(),
                    letter: Some([step.line, step.column]),
                },
            });
            Some(RunFailure {
                steps: steps.collect(),
                message: fault.message,
            })
        }
        _ => None,
    }
}
