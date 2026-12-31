use rhai::{Dynamic, Map};

/// What a unit knows of the burst of its team.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct UnitBurst {
    /// Ticks its call for the burst still counts.
    pub call: u32,
    /// What its team has gathered.
    pub gathered: f32,
    /// What its team must gather.
    pub full: f32,
    /// Whether the team can start its burst.
    pub is_ready: bool,
    /// What the hit it is receiving adds to the burst of the attacker.
    pub(crate) given: f32,
}

impl UnitBurst {
    /// The burst as the scripts see it.
    pub(super) fn script_value(&self) -> Dynamic {
        let entries: [(&str, Dynamic); 3] = [
            ("gathered", self.gathered.into()),
            ("full", self.full.into()),
            ("is_ready", self.is_ready.into()),
        ];
        let map: Map = entries
            .into_iter()
            .map(|(name, value)| (name.into(), value))
            .collect();
        map.into()
    }
}
