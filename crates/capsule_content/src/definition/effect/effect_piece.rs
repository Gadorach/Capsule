use serde::{Deserialize, Serialize};

use super::{ColourSway, PieceFacing, PieceOrbit, SharedSpin};
use crate::definition::common::left_out::is_unset;

/// A piece of a scene that swells and fades.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct EffectPiece {
    /// Position of the piece in the scene.
    pub piece: usize,
    /// Positions of the pieces that the teams after the first one have instead, the last one for the rest.
    #[serde(skip_serializing_if = "is_unset")]
    pub other_teams: Vec<usize>,
    /// Positions chance chooses the one of each copy from instead.
    #[serde(skip_serializing_if = "is_unset")]
    pub choices: Vec<usize>,
    /// Ticks before it appears.
    #[serde(skip_serializing_if = "is_unset")]
    pub delay: u32,
    /// Ticks it lasts, or nothing for as long as its effect.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ticks: Option<u32>,
    /// Whether there is one on each point of the body where a power shows, instead of one where the effect is.
    #[serde(skip_serializing_if = "is_unset")]
    pub is_on_points: bool,
    /// Distance it goes up in each tick, whatever the size of its effect.
    #[serde(skip_serializing_if = "is_unset")]
    pub rise: f32,
    /// How it goes around the effect, if it does.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub orbit: Option<PieceOrbit>,
    /// How it faces the camera before anything else turns it, instead of keeping the axes of its effect.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub facing: Option<PieceFacing>,
    /// What it is stretched by along its axes, by moment: the tick, then the three numbers.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sizes: Vec<[f32; 4]>,
    /// What it is stretched by from its first tick whatever the size of its effect, and that its moments add to until
    /// it is as large as this effect.
    #[serde(skip_serializing_if = "is_unset")]
    pub head_start: f32,
    /// What it is stretched by on top of that along each of its axes, in turn from one tick to the next.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pulse: Vec<[f32; 3]>,
    /// Share of it that is seen, by moment: the tick, then the share.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub opacities: Vec<[f32; 2]>,
    /// Whether chance chooses how it is turned around each of its axes, X first.
    #[serde(skip_serializing_if = "is_unset")]
    pub any_turn: [bool; 3],
    /// Whether chance chooses it again in each tick.
    #[serde(skip_serializing_if = "is_unset")]
    pub turns_anew: bool,
    /// How it is turned once and for all, whatever else turns it, in degrees around each of its axes.
    #[serde(skip_serializing_if = "is_unset")]
    pub turn: [f32; 3],
    /// How it turns in each tick around each of its axes, in degrees.
    #[serde(skip_serializing_if = "is_unset")]
    pub spin: [f32; 3],
    /// How it turns on top of that, when chance chooses it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shared_spin: Option<SharedSpin>,
    /// Moment of its colours, or nothing for the one that has the number of its team.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frame: Option<f32>,
    /// How this moment changes instead, if it does.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sway: Option<ColourSway>,
}

impl EffectPiece {
    /// Position of the piece that a team has.
    #[must_use]
    pub fn piece_of(&self, team: usize) -> usize {
        let others = &self.other_teams;
        let own = team
            .checked_sub(1)
            .and_then(|other| others.get(other).or(others.last()));
        own.copied().unwrap_or(self.piece)
    }

    /// Tick after which nothing of it is seen any more, unless it lasts as long as its effect.
    #[must_use]
    pub fn end(&self) -> Option<u32> {
        Some(self.delay + self.ticks?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_teams_after_the_first_one_can_have_pieces_of_their_own() {
        let shared = EffectPiece {
            piece: 4,
            ..EffectPiece::default()
        };
        assert_eq!([0, 1, 5].map(|team| shared.piece_of(team)), [4, 4, 4]);
        let apart = EffectPiece {
            other_teams: vec![7, 8],
            ..shared
        };
        assert_eq!([0, 1, 2, 3].map(|team| apart.piece_of(team)), [4, 7, 8, 8]);
    }
}
