use std::sync::Arc;

use glam::Vec3;
use rhai::{Engine, INT};

use super::{SeenBody, Surroundings};
use crate::script::register_read_fields;
use crate::unit::{CarrierId, UnitId, UnitProfile, UnitState, unit_fields};

/// A unit of the battle, as the behaviours that see the units do.
///
/// The scripts read in it everything the expressions of the rules read in a unit.
#[derive(Debug, Clone)]
pub(crate) struct Bystander {
    around: Arc<Surroundings>,
    unit: UnitId,
}

impl Bystander {
    /// The unit with an identifier.
    pub(super) fn new(around: &Arc<Surroundings>, unit: UnitId) -> Self {
        Self {
            around: Arc::clone(around),
            unit,
        }
    }

    /// Every unit that has not left.
    pub(super) fn all(around: &Arc<Surroundings>) -> impl Iterator<Item = Self> {
        let units = around.units.iter().enumerate();
        units
            .filter(|(_, unit)| !unit.state.is_gone)
            .map(|(index, _)| Self::new(around, UnitId(index)))
    }

    /// Its identifier.
    pub(in crate::battle::projectile) const fn id(&self) -> UnitId {
        self.unit
    }

    /// Its team.
    pub(in crate::battle::projectile) fn team(&self) -> usize {
        self.body().state.team
    }

    /// The borg it is.
    pub(in crate::battle::projectile) fn profile(&self) -> &Arc<UnitProfile> {
        &self.body().profile
    }

    fn body(&self) -> &SeenBody {
        &self.around.units[self.unit.0]
    }

    /// The unit whose body it stands on, if any.
    fn carrier(&self) -> Option<UnitId> {
        match self.body().state.ride.map(|ride| ride.carrier) {
            Some(CarrierId::Unit(carrier)) => Some(carrier),
            _ => None,
        }
    }

    /// Lets the scripts read the units.
    pub(crate) fn register(engine: &mut Engine) {
        register_read_fields::<Self, UnitState>(engine, unit_fields());
        engine
            .register_type_with_name::<Self>("Bystander")
            .register_fn("==", |first: Self, second: Self| first.unit == second.unit)
            .register_fn("!=", |first: Self, second: Self| first.unit != second.unit)
            .register_get("position", |unit: &mut Self| unit.body().state.position)
            .register_get("movement", |unit: &mut Self| unit.body().movement)
            .register_get("last_movement", |unit: &mut Self| unit.body().last_movement)
            .register_get("crowding", |unit: &mut Self| unit.body().state.crowding)
            .register_get("is_crowded", |unit: &mut Self| unit.body().is_crowded())
            .register_get("weight", |unit: &mut Self| unit.body().weight)
            .register_get("height", |unit: &mut Self| unit.body().height)
            .register_get("width", |unit: &mut Self| unit.body().width)
            .register_get("scale", |unit: &mut Self| unit.body().scale)
            .register_get("is_fighting", |unit: &mut Self| unit.body().is_fighting)
            .register_get("is_safe", |unit: &mut Self| unit.body().state.is_safe())
            .register_get("can_be_held", |unit: &mut Self| unit.body().can_be_held())
            .register_get("is_nowhere", |unit: &mut Self| unit.body().is_nowhere())
            .register_get("was_waited_for", |unit: &mut Self| {
                unit.body().state.was_waited_for
            })
            .register_get("presses", |unit: &mut Self| unit.body().presses)
            .register_fn("joint", |unit: &mut Self, slot: INT| {
                unit.body().joint_place(slot)
            })
            .register_fn("at_joint", |unit: &mut Self, slot: INT, place: Vec3| {
                unit.body().joint(slot).transform_point3(place)
            })
            .register_fn("in_joint", |unit: &mut Self, slot: INT, place: Vec3| {
                unit.body().joint(slot).inverse().transform_point3(place)
            })
            .register_get("stands_on_unit", |unit: &mut Self| unit.carrier().is_some())
            .register_fn("stands_on", |unit: &mut Self, other: Self| {
                unit.carrier() == Some(other.unit)
            })
            .register_fn("is_linked_to", |unit: &mut Self, other: Self| {
                unit.around.are_linked(unit.unit, other.unit)
            });
    }
}

impl AsRef<UnitState> for Bystander {
    fn as_ref(&self) -> &UnitState {
        &self.body().state
    }
}
