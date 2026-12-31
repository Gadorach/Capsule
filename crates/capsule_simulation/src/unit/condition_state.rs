use rhai::{Dynamic, INT, Map};

/// Something that lasts on a unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ConditionState {
    /// How strong it is.
    pub level: i32,
    /// Ticks left.
    pub ticks: u32,
}

impl ConditionState {
    /// The condition as the scripts see it.
    pub(crate) fn script_value(self) -> Dynamic {
        let values = [("level", INT::from(self.level)), ("ticks", INT::from(self.ticks))];
        let values = values.map(|(name, value)| (name.into(), value.into()));
        Map::from(values).into()
    }
}
