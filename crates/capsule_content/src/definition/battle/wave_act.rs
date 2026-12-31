use serde::{Deserialize, Serialize};

use super::{Engagement, Refusal, StartPlan};
use crate::definition::common::DefinitionId;

/// What a step of a battle does.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "act", rename_all = "snake_case")]
pub enum WaveAct {
    /// A unit comes.
    Send(WaveUnit),
    /// The list goes back by some steps.
    Repeat {
        /// Number of steps.
        steps: usize,
    },
    /// The voices of some units are not heard any more.
    Silence {
        /// Whose units, or nothing for everyone.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        commander: Option<DefinitionId>,
    },
    /// The voices of some units are heard again.
    EndSilence {
        /// Whose units, or nothing for everyone.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        commander: Option<DefinitionId>,
    },
    /// Someone speaks.
    Speak {
        /// Who speaks.
        commander: DefinitionId,
        /// Number of the text.
        text: u32,
        /// Whether the face of the speaker appears.
        shows_face: bool,
        /// Whether the text waits for the end of the previous voice.
        waits: bool,
    },
    /// The cameras of the players show another unit.
    Watch {
        /// The borg they show.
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
    /// The music changes.
    Music {
        /// Number of the music.
        number: u32,
    },
    /// Nothing, after the usual wait.
    Nothing,
}

/// A unit that comes during a battle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WaveUnit {
    /// The borg, or a group one of which is drawn at the start of the battle.
    #[serde(flatten)]
    pub source: WaveSource,
    /// Level of the borg.
    pub level: i32,
    /// Who leads it, or nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commander: Option<DefinitionId>,
    /// How well the machine plays it, from 0 to 15.
    pub skill: u32,
    /// Manner of speaking of the one who leads it.
    pub manner: u32,
    /// What the unit tries to do.
    #[serde(default)]
    pub engagement: Engagement,
    /// What the unit never does.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub refusals: Vec<Refusal>,
    /// Whether it counts among the special units.
    pub is_special: bool,
    /// Whether beating it can end the battle.
    pub is_marked: bool,
    /// How it comes.
    pub start: StartPlan,
}

/// Which borg comes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WaveSource {
    /// Always the same one.
    Borg(DefinitionId),
    /// One of a group.
    Group(DefinitionId),
}
