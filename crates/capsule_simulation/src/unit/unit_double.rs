use capsule_script::convert::number;
use glam::Vec3;
use rhai::{Dynamic, Map};

/// Names of the values in the scripts.
const AWAY: &str = "away";
const OPACITY: &str = "opacity";

const DOUBLE: &str = "nothing, or a way to go and an opacity";

/// A double of a unit, which does all that the unit does beside it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UnitDouble {
    /// Way from the unit to its double.
    pub away: Vec3,
    /// How little it is seen through, 1 being not at all.
    pub opacity: f32,
}

impl UnitDouble {
    /// Reads what a script gives.
    pub(super) fn read(value: &Dynamic) -> Result<Option<Self>, &'static str> {
        if value.is_unit() {
            return Ok(None);
        }
        let values = value.as_map_ref().map_err(|_| DOUBLE)?;
        let away = values.get(AWAY).and_then(|away| away.clone().try_cast());
        Ok(Some(Self {
            away: away.ok_or(DOUBLE)?,
            opacity: number(values.get(OPACITY).ok_or(DOUBLE)?)?,
        }))
    }

    /// What the scripts read.
    pub(super) fn to_dynamic(self) -> Dynamic {
        let values = [
            (AWAY, Dynamic::from(self.away)),
            (OPACITY, Dynamic::from(self.opacity)),
        ];
        let values: Map = values
            .into_iter()
            .map(|(name, value)| (name.into(), value))
            .collect();
        values.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_script_reads_back_the_double_it_has_made() {
        let double = UnitDouble {
            away: Vec3::new(1.0, 0.0, -2.0),
            opacity: 0.5,
        };
        assert_eq!(UnitDouble::read(&double.to_dynamic()), Ok(Some(double)));
        assert_eq!(UnitDouble::read(&Dynamic::UNIT), Ok(None));
    }

    #[test]
    fn a_double_needs_a_place_and_an_opacity() {
        let away = Map::from([(AWAY.into(), Dynamic::from(Vec3::X))]);
        let opacity = Map::from([(OPACITY.into(), 1.0_f32.into())]);
        for values in [away, opacity] {
            assert!(UnitDouble::read(&values.into()).is_err());
        }
    }
}
