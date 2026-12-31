use std::fmt::{self, Debug, Formatter};

use glam::{Quat, Vec2, Vec3};
use rhai::{Array, Dynamic, Map};

use crate::arena::Crossing;
use crate::battle::{Luck, Projectile};
use crate::input::{UnitCommand, UnitInput};
use crate::unit::UnitState;

/// What is written of a value that every unit reads and no script can change.
const CONSTANT: &str = "constant";
/// What is written of a value of a type that is not among the known ones, before the name of the type.
const UNKNOWN: &str = "unknown";

/// Writes a value, unless it is of another type.
type Writer = fn(&Dynamic, &mut Formatter<'_>) -> Option<fmt::Result>;

/// How to write the values that are not of the types of the scripts themselves, which only write their name.
const WRITERS: [Writer; 9] = [
    write::<Vec3>,
    write::<Vec2>,
    write::<Quat>,
    write::<UnitState>,
    write::<UnitInput>,
    write::<UnitCommand>,
    write::<Projectile>,
    write::<Crossing>,
    write::<Luck>,
];

/// A value the scripts keep, all of which is written.
struct StateValue<'a>(&'a Dynamic);

impl Debug for StateValue<'_> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let Self(value) = self;
        if value.is_shared() && value.is_read_only() {
            return formatter.write_str(CONSTANT);
        }
        if let Some(map) = value.read_lock::<Map>() {
            return write_map(map.iter().map(|(name, value)| (name.as_str(), value)), formatter);
        }
        if let Some(list) = value.read_lock::<Array>() {
            return formatter
                .debug_list()
                .entries(list.iter().map(StateValue))
                .finish();
        }
        if let Some(result) = WRITERS.iter().find_map(|write| write(value, formatter)) {
            return result;
        }
        let is_simple = value.is_unit()
            || value.is_bool()
            || value.is_int()
            || value.is_float()
            || value.is_char()
            || value.is_string();
        if is_simple {
            Debug::fmt(value, formatter)
        } else {
            write!(formatter, "{UNKNOWN} {}", value.type_name())
        }
    }
}

/// Writes all of some named values.
pub(crate) fn write_map<'a>(
    values: impl Iterator<Item = (&'a str, &'a Dynamic)>,
    formatter: &mut Formatter<'_>,
) -> fmt::Result {
    let values = values.map(|(name, value)| (name, StateValue(value)));
    formatter.debug_map().entries(values).finish()
}

fn write<T: Debug + Clone + Send + Sync + 'static>(
    value: &Dynamic,
    formatter: &mut Formatter<'_>,
) -> Option<fmt::Result> {
    let value = value.read_lock::<T>()?;
    Some(Debug::fmt(&*value, formatter))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn written(value: impl Into<Dynamic>) -> String {
        format!("{:?}", StateValue(&value.into()))
    }

    #[test]
    fn everything_a_script_keeps_is_written() {
        let place = |height| Dynamic::from(Vec3::new(0.0, height, 0.0));
        let kept = |height| {
            let list: Array = vec![place(height), 3.into(), "word".into()];
            Map::from([("list".into(), list.into())])
        };
        assert_eq!(
            written(kept(0.5)),
            r#"{"list": [Vec3(0.0, 0.5, 0.0), 3, "word"]}"#
        );
        assert_ne!(written(kept(0.5)), written(kept(0.500_000_06)));
    }

    #[test]
    fn a_shared_value_is_written_unless_it_never_changes() {
        let value = Dynamic::from_map(Map::from([("count".into(), 2.into())]));
        assert_eq!(written(value.clone().into_shared()), r#"{"count": 2}"#);
        assert_eq!(written(value.into_read_only().into_shared()), CONSTANT);
    }

    #[test]
    fn a_value_that_cannot_be_written_shows_itself() {
        #[derive(Clone)]
        struct Hidden;
        assert!(written(Dynamic::from(Hidden)).starts_with(UNKNOWN));
    }
}
