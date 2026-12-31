use std::collections::BTreeMap;

use glam::Vec3;

use crate::angle::Heading;

const FULL_TURN: f32 = 360.0;

/// Where a unit starts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StartPlace {
    /// Where its feet are.
    pub position: Vec3,
    /// Direction it looks at.
    pub facing: Heading,
}

/// How far the units are from each other when a battle starts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Formation {
    /// Distance between two teams that face each other.
    pub distance: f32,
    /// Distance between two units of a team.
    pub spacing: f32,
}

impl Formation {
    /// A place for each unit from its team, the teams standing in a circle and looking at its centre.
    #[must_use]
    pub fn places(&self, teams: &[usize]) -> Vec<StartPlace> {
        let mut sizes: BTreeMap<usize, usize> = BTreeMap::new();
        for &team in teams {
            *sizes.entry(team).or_default() += 1;
        }
        let radius = if sizes.len() > 1 { self.distance / 2.0 } else { 0.0 };
        let mut placed: BTreeMap<usize, usize> = BTreeMap::new();
        teams
            .iter()
            .map(|team| {
                let side = sizes.range(..team).count() as f32 / sizes.len() as f32;
                let rank = placed.entry(*team).or_default();
                let last = sizes.get(team).map_or(0, |size| size - 1);
                let shift = (*rank as f32 - last as f32 / 2.0) * self.spacing;
                *rank += 1;
                let facing = Heading::from_degrees(side * FULL_TURN);
                let front = facing.vector();
                StartPlace {
                    position: Vec3::Y.cross(front) * shift - front * radius,
                    facing,
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FORMATION: Formation = Formation {
        distance: 1000.0,
        spacing: 100.0,
    };

    #[test]
    fn a_unit_alone_starts_in_the_middle() {
        let places = FORMATION.places(&[0]);
        assert_eq!(places.len(), 1);
        assert!(places[0].position.length() < 1e-3, "{places:?}");
    }

    #[test]
    fn two_teams_face_each_other() {
        let places = FORMATION.places(&[0, 1, 1]);
        assert!(
            places[0].position.distance(Vec3::NEG_Z * 500.0) < 1e-3,
            "{places:?}"
        );
        assert_eq!(places[0].facing.degrees(), 0.0);
        assert_eq!(places[1].facing.degrees(), 180.0);
        assert!((places[1].position.distance(places[2].position) - 100.0).abs() < 1e-3);
        let middle = places[1].position.midpoint(places[2].position);
        assert!(middle.distance(Vec3::Z * 500.0) < 1e-3, "{places:?}");
    }
}
