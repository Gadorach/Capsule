use capsule_model::material::Material;
use capsule_model::trail::TrailShape;
use serde::{Deserialize, Serialize};

use super::{TrailBlend, TrailTint};

/// A ribbon that goes through the last places of the two ends of a weapon.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrailDefinition {
    /// Joint of the body its ends are tied to.
    #[serde(default)]
    pub joint: usize,
    /// Part of the body they are tied to instead, if there is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<String>,
    /// Its two ends, relative to what they are tied to.
    pub ends: [[f32; 3]; 2],
    /// Ticks after which it leaves a place.
    pub length: usize,
    /// Red, green, blue and alpha, from 0 to 1.
    pub colour: [f32; 4],
    /// Colours that the teams after the first one have instead, the last one for the rest.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub other_teams: Vec<[f32; 4]>,
    /// Share of it that is seen.
    pub opacity: f32,
    /// How it is mixed with what is behind it.
    #[serde(default)]
    pub blend: TrailBlend,
    /// What shows it, by its position in the pictures of the rules, or nothing for a plain colour.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<usize>,
    /// Whether it goes with the unit, so that only the movement of the weapon shows it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub follows_unit: bool,
    /// Whether its ends lie across the way of what leaves it, whatever its turns.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub lies_across: bool,
    /// Name of the one the weapon leaves instead while the body of its unit is mirrored, or nothing for this one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mirrored: Option<String>,
}

impl TrailDefinition {
    /// Its colour for a team.
    #[must_use]
    pub fn colour_of(&self, team: usize) -> [f32; 4] {
        let others = &self.other_teams;
        let own = team
            .checked_sub(1)
            .and_then(|other| others.get(other).or(others.last()));
        own.copied().unwrap_or(self.colour)
    }

    /// What it goes through, and for how long.
    #[must_use]
    pub fn shape(&self) -> TrailShape {
        TrailShape {
            ends: self.ends.map(Into::into),
            length: self.length,
            follows_base: self.follows_unit,
            lies_across: self.lies_across,
        }
    }

    /// The surface of its ribbon for a team, `rest` being the one of a ribbon that nothing paints.
    /// `tint` is the look the borgs of a colour give to all theirs, if they give one.
    #[must_use]
    pub fn paint(&self, rest: &Material, team: usize, tint: Option<&TrailTint>) -> Material {
        let (colour, blend) = tint.map_or_else(
            || (self.colour_of(team), self.blend),
            |tint| (tint.colour, tint.blend),
        );
        let [red, green, blue, alpha] = colour;
        Material {
            diffuse: [red, green, blue].into(),
            ambient: [red, green, blue].into(),
            alpha: alpha * self.opacity,
            blend: blend.into(),
            ..rest.clone()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_teams_after_the_first_one_can_have_colours_of_their_own() {
        let trail = |others: &str| -> TrailDefinition {
            let text = format!(
                "ends = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0]]\nlength = 4\ncolour = [1.0, 0.0, 0.0, 1.0]\nopacity = 1.0\n{others}"
            );
            toml::from_str(&text).expect("a valid trail")
        };
        let red = [0, 1].map(|team| trail("").colour_of(team)[0]);
        assert_eq!(red, [1.0, 1.0]);
        let apart = trail("other_teams = [[0.0, 0.0, 1.0, 1.0]]");
        assert_eq!([0, 1, 3].map(|team| apart.colour_of(team)[0]), [1.0, 0.0, 0.0]);
    }
}
