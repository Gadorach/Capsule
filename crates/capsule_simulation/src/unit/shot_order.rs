use capsule_script::convert::{number, text};
use glam::Vec3;
use rhai::{Dynamic, ImmutableString, Map};

/// Fields of what a script asks for.
const NAME: &str = "name";
const DELAY: &str = "delay";
const PLACE: &str = "place";
const SIZE: &str = "size";
const EXPECTED: &str = "a name, a table with a name, or a list of them";
/// What a unit shoots by itself has its usual size.
const USUAL_SIZE: f32 = 1.0;

/// Something a unit is asked to shoot.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ShotOrder {
    /// Name of the projectile in the borg.
    pub(crate) name: ImmutableString,
    /// Ticks it waits for, if it is something that can wait.
    pub(crate) delay: f32,
    /// Where it leaves from, or nothing for its joint on the unit.
    pub(crate) place: Option<Vec3>,
    /// What its size is multiplied by.
    pub(crate) size: f32,
}

impl ShotOrder {
    /// What a script asks for: a name, a table with a name and anything else that is not usual, or a list of them.
    pub(super) fn asked(value: Dynamic) -> Result<Vec<Self>, &'static str> {
        if value.is_array() {
            let orders = value.into_typed_array().map_err(|_| EXPECTED)?;
            return orders.into_iter().map(Self::one).collect();
        }
        Self::one(value).map(|order| vec![order])
    }

    /// What leaves at once.
    pub(crate) fn now(name: ImmutableString) -> Self {
        Self {
            name,
            delay: 0.0,
            place: None,
            size: USUAL_SIZE,
        }
    }

    fn one(value: Dynamic) -> Result<Self, &'static str> {
        if value.is_string() {
            return text(value).map(Self::now);
        }
        let asked: Map = value.try_cast().ok_or(EXPECTED)?;
        Ok(Self {
            name: text(asked.get(NAME).cloned().unwrap_or_default())?,
            delay: asked.get(DELAY).map_or(Ok(0.0), number)?,
            place: match asked.get(PLACE).cloned() {
                Some(place) => Some(place.try_cast().ok_or(EXPECTED)?),
                None => None,
            },
            size: asked.get(SIZE).map_or(Ok(USUAL_SIZE), number)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_alone_does_not_wait() {
        let order = |name: &str, delay| ShotOrder {
            delay,
            ..ShotOrder::now(name.into())
        };
        assert_eq!(ShotOrder::asked("shot".into()), Ok(vec![order("shot", 0.0)]));
        let image = Map::from([("name".into(), "image".into()), ("delay".into(), 20.into())]);
        assert_eq!(
            ShotOrder::asked(image.clone().into()),
            Ok(vec![order("image", 20.0)])
        );
        let both = Dynamic::from_array(vec![image.into(), "shot".into()]);
        assert_eq!(
            ShotOrder::asked(both),
            Ok(vec![order("image", 20.0), order("shot", 0.0)])
        );
        assert_eq!(ShotOrder::asked(Dynamic::from_array(Vec::new())), Ok(Vec::new()));
        assert!(ShotOrder::asked(Map::from([("delay".into(), 20.into())]).into()).is_err());
        assert!(ShotOrder::asked(3.into()).is_err());
    }

    #[test]
    fn a_table_says_where_it_leaves_from() {
        let place = Vec3::new(1.0, 2.0, 3.0);
        let asked = Map::from([
            ("name".into(), "soul".into()),
            ("place".into(), Dynamic::from(place)),
            ("size".into(), 2.into()),
        ]);
        let order = ShotOrder {
            place: Some(place),
            size: 2.0,
            ..ShotOrder::now("soul".into())
        };
        assert_eq!(ShotOrder::asked(asked.into()), Ok(vec![order]));
        let wrong = Map::from([("name".into(), "soul".into()), ("place".into(), 3.into())]);
        assert!(ShotOrder::asked(wrong.into()).is_err());
    }
}
