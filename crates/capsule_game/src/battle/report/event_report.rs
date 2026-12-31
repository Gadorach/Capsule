use capsule_content::definition::common::DefinitionId;
use capsule_simulation::battle::BattleEvent;
use capsule_simulation::unit::{CameraRequest, MusicCall, UnitId};
use serde::Serialize;

/// Something that has happened in the last tick, `kind` telling what.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum EventReport {
    /// A borg takes a place in the battle.
    Arrived {
        /// Position of the unit in the list.
        unit: usize,
    },
    /// The borg that arrives takes the place of one of its squad that has left for it.
    Relieved {
        /// Position of the unit in the list.
        unit: usize,
    },
    /// Two units become one borg.
    Fused {
        /// Position in the list of the one that moves it.
        unit: usize,
    },
    /// A borg has no hit points left.
    Defeated {
        /// Position of the unit in the list.
        unit: usize,
        /// Position in the list of the unit that has hit it last.
        by: Option<usize>,
        /// Energy the borg is worth.
        cost: f32,
    },
    /// A borg that has been defeated explodes.
    Exploded {
        /// Position of the unit in the list.
        unit: usize,
        /// Position in the list of the unit that has hit it last.
        by: Option<usize>,
    },
    /// A team bursts.
    Burst {
        /// Position of the team in the list.
        team: usize,
    },
    /// A unit starts an attack without any ammunition left for it.
    OutOfAmmunition {
        /// Position of the unit in the list.
        unit: usize,
        /// The ammunition, by the name the borg gives it.
        ammunition: String,
    },
    /// The controller of the player of a borg vibrates.
    Rumbled {
        /// Position of the unit in the list.
        unit: usize,
        /// Number of the pattern.
        pattern: u32,
    },
    /// A unit asks the camera of its player to show what it does.
    CameraAsked {
        /// Position of the unit.
        unit: usize,
        /// The shots, or nothing for the usual camera.
        shots: Option<DefinitionId>,
    },
    /// A colour is added to a unit for a moment.
    Glowed {
        /// Position of the unit.
        unit: usize,
        /// The colour.
        glow: DefinitionId,
    },
    /// The lights change for a while.
    LightsFaded {
        /// How they change.
        fade: DefinitionId,
    },
    /// Someone speaks.
    Spoke {
        /// Who speaks.
        commander: DefinitionId,
        /// Number of the text.
        text: u32,
        /// Whether the face of the speaker appears.
        shows_face: bool,
    },
    /// The players look at a borg.
    Watched {
        /// The borg.
        borg: DefinitionId,
        /// Its joint they look at.
        joint: u32,
        /// Distance they come to.
        distance: f32,
        /// Ticks they stay there.
        ticks: u32,
        /// Whether the battle stands still meanwhile.
        stops: bool,
    },
    /// An obstacle breaks.
    ObstacleBroken {
        /// Its position among the obstacles.
        obstacle: usize,
    },
    /// The music changes.
    MusicChanged {
        /// Number of the music.
        number: u32,
    },
    /// A unit asks for another music.
    MusicCalled {
        /// Name of the list of music it is taken from.
        list: String,
        /// Ticks the current one takes to fade, then the new one to be fully heard.
        fade_ticks: u32,
    },
}

impl From<&BattleEvent> for EventReport {
    fn from(event: &BattleEvent) -> Self {
        match event.clone() {
            BattleEvent::Arrived { unit } => Self::Arrived { unit: unit.index() },
            BattleEvent::Relieved { unit } => Self::Relieved { unit: unit.index() },
            BattleEvent::Fused { unit } => Self::Fused { unit: unit.index() },
            BattleEvent::Defeated { unit, by, cost } => Self::Defeated {
                unit: unit.index(),
                by: by.map(UnitId::index),
                cost,
            },
            BattleEvent::Exploded { unit, by } => Self::Exploded {
                unit: unit.index(),
                by: by.map(UnitId::index),
            },
            BattleEvent::Burst { team } => Self::Burst { team },
            BattleEvent::OutOfAmmunition { unit, ammunition } => Self::OutOfAmmunition {
                unit: unit.index(),
                ammunition,
            },
            BattleEvent::Rumbled { unit, pattern } => Self::Rumbled {
                unit: unit.index(),
                pattern,
            },
            BattleEvent::CameraAsked { unit, request } => Self::CameraAsked {
                unit: unit.index(),
                shots: match request {
                    CameraRequest::Shots { cue, .. } => Some(cue.shots),
                    CameraRequest::Usual => None,
                },
            },
            BattleEvent::Glowed { unit, request } => Self::Glowed {
                unit: unit.index(),
                glow: request.glow,
            },
            BattleEvent::LightsFaded { fade } => Self::LightsFaded { fade },
            BattleEvent::Spoke {
                commander,
                text,
                shows_face,
            } => Self::Spoke {
                commander,
                text,
                shows_face,
            },
            BattleEvent::Watched {
                borg,
                joint,
                distance,
                ticks,
                stops,
            } => Self::Watched {
                borg,
                joint,
                distance,
                ticks,
                stops,
            },
            BattleEvent::ObstacleBroken { obstacle } => Self::ObstacleBroken { obstacle },
            BattleEvent::MusicChanged { number } => Self::MusicChanged { number },
            BattleEvent::MusicCalled(MusicCall { list, fade_ticks }) => {
                Self::MusicCalled { list, fade_ticks }
            }
        }
    }
}
