use rhai::serde::from_dynamic;
use rhai::{Dynamic, ImmutableString};
use serde::Deserialize;

use super::{LimbState, UnitProfile};

const EXPECTED: &str = "true, the name of a clip or of a sequence, or a map with that `clip`";

/// What an action asks some limbs to play apart from the rest of the body.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum LimbRequest {
    /// They go on with what they play, whatever the rest of the body starts.
    GoOn,
    /// They start something.
    Start(LimbStart),
}

/// What some limbs start.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct LimbStart {
    /// Name of a clip or of a sequence, or nothing at all.
    clip: ImmutableString,
    /// Ticks the previous pose takes to leave, instead of the ones of the clip.
    blend_ticks: Option<u32>,
    /// Frame the clip starts on, instead of its own.
    start_frame: Option<f32>,
}

impl LimbRequest {
    /// Reads what a script gives: `true` to go on, a name alone, or a map.
    pub(crate) fn read(value: &Dynamic) -> Result<Self, &'static str> {
        if value.as_bool() == Ok(true) {
            return Ok(Self::GoOn);
        }
        let start = match value.read_lock::<ImmutableString>() {
            Some(clip) => LimbStart {
                clip: clip.clone(),
                ..LimbStart::default()
            },
            None => from_dynamic(value).map_err(|_| EXPECTED)?,
        };
        Ok(Self::Start(start))
    }

    /// Does what is asked, and gives whether the limbs play something of their own.
    ///
    /// Limbs that followed the body until then leave its pose, or go on with what it plays.
    pub(crate) fn apply(self, limb: &mut Option<LimbState>, body: LimbState, profile: &UnitProfile) -> bool {
        match self {
            Self::GoOn => limb.get_or_insert(body).go_on(),
            Self::Start(start) => {
                if !profile.can_play(&start.clip) {
                    return false;
                }
                let limb = limb.get_or_insert(body);
                limb.start(start.clip, profile);
                if let Some(ticks) = start.blend_ticks {
                    limb.animation.blend_for(ticks);
                }
                if let Some(frame) = start.start_frame {
                    limb.animation.go_to(frame);
                }
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use rhai::Map;

    use super::*;

    #[test]
    fn a_name_alone_starts_a_clip() {
        let request = LimbRequest::read(&"flap".into());
        let start = LimbStart {
            clip: "flap".into(),
            ..LimbStart::default()
        };
        assert_eq!(request, Ok(LimbRequest::Start(start)));
    }

    #[test]
    fn a_map_tells_how_the_clip_starts() {
        let map = Map::from([
            ("clip".into(), "flap".into()),
            ("blend_ticks".into(), Dynamic::from_int(4)),
            ("start_frame".into(), Dynamic::from_float(8.0)),
        ]);
        let start = LimbStart {
            clip: "flap".into(),
            blend_ticks: Some(4),
            start_frame: Some(8.0),
        };
        assert_eq!(LimbRequest::read(&map.into()), Ok(LimbRequest::Start(start)));
    }

    #[test]
    fn limbs_go_on_when_they_are_asked_to() {
        assert_eq!(
            LimbRequest::read(&Dynamic::from_bool(true)),
            Ok(LimbRequest::GoOn)
        );
        assert_eq!(LimbRequest::read(&Dynamic::from_int(4)), Err(EXPECTED));
    }
}
