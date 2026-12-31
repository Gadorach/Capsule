use serde::Deserialize;

use super::asked_call::AskedCall;
use super::imported_step::ImportedStep;
use super::unit_sounds::ScriptCall;

/// What the scripts of a borg do when it launches something.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum LaunchBinding {
    /// They ask its program for something.
    Call(AskedCall),
    /// They throw the wave of a blade themselves.
    Slash {
        /// Its record.
        slash: u16,
    },
}

impl LaunchBinding {
    /// Whether something a script asks the program for launches it.
    pub(super) fn is_called_by(self, call: ScriptCall) -> bool {
        matches!(self, Self::Call(asked) if asked.answers(call))
    }

    /// How many times a step of the scripts launches it.
    pub(super) fn count_in(self, step: &ImportedStep) -> usize {
        match self {
            Self::Call(asked) => step.calls.iter().filter(|call| asked.answers(**call)).count(),
            Self::Slash { slash } => step.slashes.iter().filter(|&&thrown| thrown == slash).count(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wave_answers_the_step_that_throws_it() {
        let launch: LaunchBinding = toml::from_str("slash = 10").expect("a valid launch");
        let throwing = ImportedStep {
            slashes: vec![10],
            ..ImportedStep::default()
        };
        let asking = ImportedStep {
            calls: vec![ScriptCall { number: 1, value: 10 }],
            ..ImportedStep::default()
        };
        assert_eq!([&throwing, &asking].map(|step| launch.count_in(step)), [1, 0]);
        assert!(toml::from_str::<LaunchBinding>("slash = 10\ncall = 1").is_err());
    }

    #[test]
    fn a_call_answers_the_step_that_asks_for_it_each_time_it_does() {
        let launch: LaunchBinding = toml::from_str("call = 1").expect("a valid launch");
        let step = ImportedStep {
            calls: [(1, 0), (2, 0), (1, 3)]
                .map(|(number, value)| ScriptCall { number, value })
                .to_vec(),
            ..ImportedStep::default()
        };
        assert_eq!(launch.count_in(&step), 2);
    }
}
