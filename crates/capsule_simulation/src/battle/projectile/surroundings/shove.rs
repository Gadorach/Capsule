use capsule_script::convert::{number, truth};
use glam::Vec3;
use rhai::{Array, Dynamic, Map};

use super::Bystander;
use crate::script::given_vector;
use crate::unit::UnitId;

const UNIT: &str = "unit";
const MOVEMENT: &str = "by";
const LIFTS: &str = "lifts";
const SPEED: &str = "speed";
const VERTICAL_SPEED: &str = "vertical_speed";
const EXPECTED: &str = "a list of tables with a unit, the movement it is pushed by, whether it lifts it and the speeds it gives it";

/// A push that something that has been shot gives to a unit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::battle) struct Shove {
    /// The unit.
    pub(in crate::battle) unit: UnitId,
    /// How far it takes it.
    pub(in crate::battle) movement: Vec3,
    /// Whether the unit leaves the floor.
    pub(in crate::battle) lifts: bool,
    /// Speed along the ground it gives it, if any.
    pub(in crate::battle) speed: Option<f32>,
    /// Vertical speed it gives it, if any.
    pub(in crate::battle) vertical_speed: Option<f32>,
}

impl Shove {
    /// Everything a script asks for.
    pub(super) fn asked(value: Dynamic) -> Result<Vec<Self>, &'static str> {
        let asked: Array = value.into_typed_array().map_err(|_| EXPECTED)?;
        asked
            .into_iter()
            .map(|asked| Self::one(asked).ok_or(EXPECTED))
            .collect()
    }

    fn one(asked: Dynamic) -> Option<Self> {
        let asked: Map = asked.try_cast()?;
        let unit: Bystander = asked.get(UNIT)?.clone().try_cast()?;
        let movement = match asked.get(MOVEMENT) {
            Some(movement) => given_vector(movement.clone()).ok()?,
            None => Vec3::ZERO,
        };
        let speed = |name: &str| match asked.get(name) {
            Some(speed) if !speed.is_unit() => number(speed).ok().map(Some),
            _ => Some(None),
        };
        Some(Self {
            unit: unit.id(),
            movement,
            lifts: match asked.get(LIFTS) {
                Some(lifts) => truth(lifts).ok()?,
                None => false,
            },
            speed: speed(SPEED)?,
            vertical_speed: speed(VERTICAL_SPEED)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::super::Surroundings;
    use super::*;
    use crate::arena::test_arena::room;

    #[test]
    fn a_push_only_changes_the_speeds_it_names() {
        let unit = UnitId(1);
        let pushed = Bystander::new(&Arc::new(Surroundings::new(&[], &[], &room())), unit);
        let push = |speeds: &[(&str, f32)]| {
            let speeds = speeds.iter().map(|&(name, speed)| (name.into(), speed.into()));
            let asked: Map = speeds
                .chain([(UNIT.into(), Dynamic::from(pushed.clone()))])
                .collect();
            Shove::asked(vec![Dynamic::from(asked)].into())
        };
        let shove = Shove {
            unit,
            movement: Vec3::ZERO,
            lifts: false,
            speed: None,
            vertical_speed: None,
        };
        assert_eq!(push(&[]), Ok(vec![shove]));
        let stops = Shove {
            speed: Some(0.0),
            vertical_speed: Some(-1.0),
            ..shove
        };
        assert_eq!(push(&[(SPEED, 0.0), (VERTICAL_SPEED, -1.0)]), Ok(vec![stops]));
    }
}
