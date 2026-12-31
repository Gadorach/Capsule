use glam::Vec3;
use rhai::{Array, Dynamic, INT, ImmutableString, Map};

/// What counts in a hit about one of the two units, as they were before the hits of the tick.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct HitSide {
    /// Whether the machine leads the unit.
    pub is_machine: bool,
    /// Whether the unit gives and takes half of the damage because the machine leads it.
    pub is_halved: bool,
    /// Whether the unit uses its burst.
    pub is_bursting: bool,
    /// Whether the unit becomes one with another, or is.
    pub has_partner: bool,
    /// Row of the tables of damage multipliers of its team.
    pub handicap: usize,
    /// Share of the damage of its strikes that its levels add.
    pub growth: f32,
    /// Hit points it had.
    pub health: f32,
    /// Hit points it started with.
    pub maximum_health: f32,
    /// Energy its team had.
    pub energy: f32,
    /// Energy its team started with.
    pub full_energy: f32,
    /// Size of the unit.
    pub scale: f32,
    /// Where the unit is.
    pub position: Vec3,
    /// How high over that place its feet are.
    pub feet_lift: f32,
    /// Where the next unit that its strikes lift comes down, when they lift any.
    pub leads_to: Option<Vec3>,
    /// Name of the borg it is.
    pub form: ImmutableString,
    /// Colour it has.
    pub colour: ImmutableString,
    /// Names of what it withstands.
    pub withstands: Vec<ImmutableString>,
}

impl HitSide {
    /// The side as the scripts see it.
    pub(super) fn script_value(&self) -> Dynamic {
        let withstands = self.withstands.iter().cloned().map(Dynamic::from);
        let entries: [(&str, Dynamic); 17] = [
            ("is_machine", self.is_machine.into()),
            ("is_halved", self.is_halved.into()),
            ("is_bursting", self.is_bursting.into()),
            ("has_partner", self.has_partner.into()),
            (
                "handicap",
                INT::try_from(self.handicap).unwrap_or(INT::MAX).into(),
            ),
            ("growth", self.growth.into()),
            ("health", self.health.into()),
            ("maximum_health", self.maximum_health.into()),
            ("energy", self.energy.into()),
            ("full_energy", self.full_energy.into()),
            ("scale", self.scale.into()),
            ("position", Dynamic::from(self.position)),
            ("feet_lift", self.feet_lift.into()),
            ("leads_to", self.leads_to.map_or(Dynamic::UNIT, Dynamic::from)),
            ("form", self.form.clone().into()),
            ("colour", self.colour.clone().into()),
            ("withstands", withstands.collect::<Array>().into()),
        ];
        let map: Map = entries
            .into_iter()
            .map(|(name, value)| (name.into(), value))
            .collect();
        map.into()
    }
}
