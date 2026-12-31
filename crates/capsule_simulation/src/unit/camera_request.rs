use capsule_content::definition::borg::sequence::CameraCue;
use capsule_content::definition::common::DefinitionId;
use rhai::serde::from_dynamic;
use rhai::{Dynamic, ImmutableString};

const CAMERA: &str = "the identifier of some camera shots, or an empty text for the usual camera";

/// What a unit asks of the camera of its player.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CameraRequest {
    /// To show for a moment what it does.
    Shots {
        /// How it is shown.
        cue: CameraCue,
        /// Whether the camera starts again when it already shows it that way.
        restarts: bool,
    },
    /// To go back to its usual place.
    Usual,
}

impl CameraRequest {
    /// What a script asks for, if it asks for anything.
    pub(crate) fn asked(value: Dynamic) -> Result<Option<Self>, &'static str> {
        if value.is_unit() {
            return Ok(None);
        }
        if value
            .clone()
            .try_cast::<ImmutableString>()
            .is_some_and(|name| name.is_empty())
        {
            return Ok(Some(Self::Usual));
        }
        let shots: DefinitionId = from_dynamic(&value).map_err(|_| CAMERA)?;
        Ok(Some(Self::Shots {
            cue: CameraCue { shots, ticks: None },
            restarts: true,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_script_asks_for_shots_for_the_usual_camera_or_for_nothing() {
        let asked = |value: Dynamic| CameraRequest::asked(value);
        assert_eq!(asked(Dynamic::UNIT), Ok(None));
        assert_eq!(asked("".into()), Ok(Some(CameraRequest::Usual)));
        assert!(
            matches!(asked("duel".into()), Ok(Some(CameraRequest::Shots { cue, .. })) if cue.shots.to_string() == "duel")
        );
        assert!(asked(Dynamic::from_int(3)).is_err());
    }
}
