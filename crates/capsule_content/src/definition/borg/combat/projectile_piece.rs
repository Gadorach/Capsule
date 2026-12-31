use serde::{Deserialize, Serialize};

use super::PiecePulse;
use crate::asset::AssetReference;

/// A piece of a scene that shows a projectile.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectilePiece {
    /// Scene it is in, or nothing for the file that holds the model of the unit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scene: Option<AssetReference>,
    /// Position of the piece in the scene.
    pub piece: usize,
    /// How many pieces, from that one, chance chooses it among.
    #[serde(default = "alone")]
    pub choices: usize,
    /// What it is stretched by along its axes, which changes nothing to the hits.
    #[serde(default = "unstretched")]
    pub stretch: [f32; 3],
    /// Moment of its colours, or nothing for the one that has the number of its team.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame: Option<f32>,
    /// Moments of its colours for each team when they are not those that have their numbers, the last one for the rest.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub team_frames: Vec<f32>,
    /// Moments of its colours it goes through in a tick, again and again.
    #[serde(default)]
    pub frame_rate: f32,
    /// Place of its origin along the axes of the projectile.
    #[serde(default)]
    pub offset: [f32; 3],
    /// Whether chance chooses how it is turned around its Z axis when it appears, and at the start of each of its pulses.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub any_turn: bool,
    /// Angles it is turned by before it is stretched and turns, in degrees: around Z first, then X, then Y.
    #[serde(default)]
    pub turn: [f32; 3],
    /// How it turns in each tick around its own axes, in degrees.
    #[serde(default)]
    pub spin: [f32; 3],
    /// Whether chance chooses which way it turns, the same one for all the pieces of a projectile.
    #[serde(default)]
    pub spins_either_way: bool,
    /// Whether chance chooses, for each of these pieces on its own, how it is turned at first and which way it turns.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub spins_freely: bool,
    /// Turn in each tick that chance shares between its X and Y axes, in degrees, after choosing how it starts and both
    /// ways, instead of its spin.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub whirl: Option<f32>,
    /// Its length along its Z axis when it is stretched along a ray or the line a projectile draws, or nothing to keep its shape.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reaches: Option<f32>,
    /// Whether it is at the beginning of the line the projectile draws, rather than where the projectile is.
    #[serde(default)]
    pub is_at_tail: bool,
    /// Whether it keeps its own size while the one of the projectile changes.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub keeps_size: bool,
    /// Whether its Z axis points to who watches it instead of following the projectile.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub faces_camera: bool,
    /// How it swells and fades again and again, if it does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pulse: Option<PiecePulse>,
    /// What its size and its opacity are multiplied by in each tick once it is over, or nothing to disappear at once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub afterglow: Option<f32>,
}

const fn alone() -> usize {
    1
}

impl ProjectilePiece {
    /// A piece that stays as it is in its scene.
    #[must_use]
    pub const fn still(scene: Option<AssetReference>, piece: usize) -> Self {
        Self {
            scene,
            piece,
            choices: alone(),
            stretch: unstretched(),
            frame: None,
            team_frames: Vec::new(),
            frame_rate: 0.0,
            offset: [0.0; 3],
            any_turn: false,
            turn: [0.0; 3],
            spin: [0.0; 3],
            spins_either_way: false,
            spins_freely: false,
            whirl: None,
            reaches: None,
            is_at_tail: false,
            keeps_size: false,
            faces_camera: false,
            pulse: None,
            afterglow: None,
        }
    }

    /// Moment of its colours for a team.
    #[must_use]
    pub fn moment(&self, team: usize) -> f32 {
        let own = self.team_frames.get(team).or(self.team_frames.last());
        self.frame.or(own.copied()).unwrap_or(team as f32)
    }
}

const fn unstretched() -> [f32; 3] {
    [1.0; 3]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_colours_are_those_of_the_team_unless_the_piece_has_its_own() {
        let piece = |text| -> ProjectilePiece { toml::from_str(text).expect("a valid piece") };
        assert_eq!(piece("piece = 1").moment(2), 2.0);
        let of_teams = piece("piece = 1\nteam_frames = [1.0, 3.0]");
        assert_eq!([0, 1, 2].map(|team| of_teams.moment(team)), [1.0, 3.0, 3.0]);
        assert_eq!(piece("piece = 1\nframe = 5.0").moment(1), 5.0);
    }
}
