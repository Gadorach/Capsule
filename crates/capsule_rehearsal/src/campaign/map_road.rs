use std::collections::{BTreeSet, VecDeque};

use capsule_screen::input::ScreenButton;
use rhai::{Dynamic, INT};

use super::RehearsalError;
use crate::game::memory::{list, number, part};

/// Buttons of the ways of a place, in the order of their list.
const WAYS: [ScreenButton; 4] = [
    ScreenButton::Down,
    ScreenButton::Up,
    ScreenButton::Right,
    ScreenButton::Left,
];

/// Where the player is, and where the player was before.
type Step = (INT, INT);

/// The way from a place of the map to another one, with the directions a player presses.
#[derive(Debug)]
pub(super) struct MapRoad {
    /// Ways and detours of each place.
    ways: Vec<[Vec<INT>; 2]>,
    /// Places the player can go to, or nothing when it is all of them.
    open: Option<BTreeSet<INT>>,
    start: Step,
}

impl MapRoad {
    /// Reads the map of the campaign.
    pub(super) fn read(memory: &Dynamic) -> Self {
        let is_replay = !part(memory, &["campaign", "replay"]).is_unit();
        let open = || numbers(memory, &["campaign", "open"]).into_iter().collect();
        Self {
            ways: list(memory, &["map", "ways"])
                .iter()
                .map(|place| [numbers(place, &["ways"]), numbers(place, &["detours"])])
                .collect(),
            open: (!is_replay).then(open),
            start: (
                number(memory, &["campaign", "place"]),
                number(memory, &["campaign", "previous"]),
            ),
        }
    }

    /// What to press first to go to a place, or nothing when the player is there.
    ///
    /// # Errors
    /// Fails when no way goes there.
    pub(super) fn first_step(&self, target: INT) -> Result<Option<ScreenButton>, RehearsalError> {
        let mut seen = BTreeSet::from([self.start]);
        let mut waiting = VecDeque::from([(self.start, None)]);
        while let Some((step, first)) = waiting.pop_front() {
            if step.0 == target {
                return Ok(first);
            }
            for (direction, button) in WAYS.into_iter().enumerate() {
                let Some(next) = self.next(step, direction) else {
                    continue;
                };
                let step = (next, step.0);
                if seen.insert(step) {
                    waiting.push_back((step, first.or(Some(button))));
                }
            }
        }
        Err(RehearsalError::NoWay { place: target })
    }

    /// Where a direction leads: back to the previous place first, then to an open one.
    fn next(&self, (place, previous): Step, direction: usize) -> Option<INT> {
        let ways = self.ways.get(usize::try_from(place).ok()?)?;
        let leads = || ways.iter().filter_map(|ways| ways.get(direction).copied());
        let is_open = |next: INT| self.open.as_ref().is_none_or(|open| open.contains(&next));
        let back = leads().find(|next| *next == previous);
        back.or_else(|| leads().find(|next| *next >= 0 && *next != place && is_open(*next)))
    }
}

fn numbers(memory: &Dynamic, path: &[&str]) -> Vec<INT> {
    let numbers = list(memory, path);
    numbers.iter().filter_map(|number| number.as_int().ok()).collect()
}

#[cfg(test)]
mod tests {
    use rhai::Engine;

    use super::*;

    const MAP: &str = r"#{
        map: #{ ways: [
            #{ ways: [1, -1, 2, -1], detours: [-1, -1, -1, -1] },
            #{ ways: [-1, 0, -1, -1], detours: [-1, -1, 3, -1] },
            #{ ways: [-1, -1, 3, 0], detours: [-1, -1, -1, -1] },
            #{ ways: [-1, -1, -1, 2], detours: [-1, -1, -1, 1] },
        ] },
        campaign: #{ open: [0, 1, 3], place: 0, previous: 0, replay: () },
    }";

    #[test]
    fn the_way_goes_through_open_places() {
        let map = |written: &str| Engine::new().eval(written).expect("a valid value");
        let road = MapRoad::read(&map(MAP));
        assert!(matches!(road.first_step(3), Ok(Some(ScreenButton::Down))));
        assert!(matches!(road.first_step(0), Ok(None)));
        assert!(matches!(
            road.first_step(2),
            Err(RehearsalError::NoWay { place: 2 })
        ));
        let replayed = map(&MAP.replace("replay: ()", "replay: 1"));
        let road = MapRoad::read(&replayed);
        assert!(matches!(road.first_step(2), Ok(Some(ScreenButton::Right))));
    }
}
