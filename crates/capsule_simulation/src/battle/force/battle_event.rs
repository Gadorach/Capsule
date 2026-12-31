use capsule_content::definition::common::DefinitionId;

use crate::unit::{CameraRequest, GlowRequest, MusicCall, UnitId};

/// Something that happens during a battle, which the units do not feel.
#[derive(Debug, Clone, PartialEq)]
pub enum BattleEvent {
    /// A borg takes a place in the battle.
    Arrived {
        /// The unit.
        unit: UnitId,
    },
    /// The borg that arrives takes the place of one of its squad that has left for it.
    Relieved {
        /// The unit.
        unit: UnitId,
    },
    /// Two units become one borg.
    Fused {
        /// The one that moves it.
        unit: UnitId,
    },
    /// A borg has no hit points left.
    Defeated {
        /// The unit.
        unit: UnitId,
        /// The unit that has hit it last.
        by: Option<UnitId>,
        /// Energy the borg is worth.
        cost: f32,
    },
    /// A borg that has been defeated explodes.
    Exploded {
        /// The unit.
        unit: UnitId,
        /// The unit that has hit it last.
        by: Option<UnitId>,
    },
    /// An obstacle breaks.
    ObstacleBroken {
        /// Its position among the obstacles.
        obstacle: usize,
    },
    /// The units of a team burst together.
    Burst {
        /// The team.
        team: usize,
    },
    /// A unit tells that it has nothing left of an ammunition it tries to use.
    OutOfAmmunition {
        /// The unit.
        unit: UnitId,
        /// The ammunition, by the name the borg gives it.
        ammunition: String,
    },
    /// The controller of the player of a unit vibrates.
    Rumbled {
        /// The unit.
        unit: UnitId,
        /// Number of the pattern.
        pattern: u32,
    },
    /// A unit asks something of the camera of its player.
    CameraAsked {
        /// The unit.
        unit: UnitId,
        /// What it asks.
        request: CameraRequest,
    },
    /// A colour is added to a unit for a moment.
    Glowed {
        /// The unit.
        unit: UnitId,
        /// The colour, and when it is seen.
        request: GlowRequest,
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
    /// The music changes.
    MusicChanged {
        /// Number of the music.
        number: u32,
    },
    /// A unit asks for another music.
    MusicCalled(MusicCall),
}
