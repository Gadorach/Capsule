use capsule_script::convert::{text, whole_number};
use rhai::{Dynamic, ImmutableString, Map};

/// What a script that does not write what it asks for should have written.
const EXPECTED: &str = "the name of a condition, a list of them, or a table with their levels";
/// Level of a condition asked for by its name alone.
const USUAL_LEVEL: i32 = 1;

/// A condition a unit is asked to receive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ConditionOrder {
    /// Name of the condition in the rules.
    pub(crate) name: ImmutableString,
    /// How strong it is.
    pub(crate) level: i32,
}

impl ConditionOrder {
    /// What a script asks for: a name, a list of names, or a table with a level for each name.
    pub(super) fn asked(value: Dynamic) -> Result<Vec<Self>, &'static str> {
        if value.is_map() {
            let levels: Map = value.try_cast().ok_or(EXPECTED)?;
            let orders = levels.into_iter().map(|(name, level)| {
                Ok(Self {
                    name: name.as_str().into(),
                    level: i32::try_from(whole_number(&level)?).map_err(|_| EXPECTED)?,
                })
            });
            return orders.collect();
        }
        let names = names(value)?.into_iter();
        Ok(names
            .map(|name| Self {
                name,
                level: USUAL_LEVEL,
            })
            .collect())
    }
}

/// The name, or the list of names, that a script gives.
pub(super) fn names(value: Dynamic) -> Result<Vec<ImmutableString>, &'static str> {
    if value.is_array() {
        let names = value.into_typed_array().map_err(|_| EXPECTED)?;
        return names.into_iter().map(text).collect();
    }
    text(value).map(|name| vec![name]).map_err(|_| EXPECTED)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn order(name: &str, level: i32) -> ConditionOrder {
        ConditionOrder {
            name: name.into(),
            level,
        }
    }

    #[test]
    fn a_condition_has_its_usual_level_without_any_other() {
        assert_eq!(ConditionOrder::asked("dizzy".into()), Ok(vec![order("dizzy", 1)]));
        let names = Dynamic::from_array(vec!["dizzy".into(), "slowed".into()]);
        assert_eq!(
            ConditionOrder::asked(names),
            Ok(vec![order("dizzy", 1), order("slowed", 1)])
        );
        let levels = Map::from([("slowed".into(), 3.into())]);
        assert_eq!(ConditionOrder::asked(levels.into()), Ok(vec![order("slowed", 3)]));
        assert!(ConditionOrder::asked(4.into()).is_err());
    }
}
