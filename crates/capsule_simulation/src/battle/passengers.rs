use super::BattleUnit;
use super::projectile::Projectile;
use crate::unit::CarrierId;

/// Takes along the units that stand on others, once all have moved.
///
/// What carries another carrier takes it along first.
pub(super) fn follow_carriers(units: &mut [BattleUnit]) {
    let mut passengers: Vec<_> = (0..units.len())
        .filter(|&index| !units[index].state().is_gone)
        .filter_map(|index| {
            let (depth, carrier) = carriers_under(units, index)?;
            matches!(carrier, CarrierId::Unit(_)).then_some((depth, index))
        })
        .collect();
    passengers.sort_unstable();
    for (_, index) in passengers {
        let Some(CarrierId::Unit(carrier)) = units[index].state().ride.map(|ride| ride.carrier) else {
            continue;
        };
        let carrier = &units[carrier.0];
        if carrier.is_fighting() {
            let shift = carrier.last_shift();
            units[index].follow(shift);
        } else {
            units[index].get_off();
        }
    }
}

/// Takes along the units that stand on something that has been shot, and those that stand on them, once all have moved.
pub(super) fn follow_shots(units: &mut [BattleUnit], shots: &[Projectile]) {
    let passengers: Vec<_> = (0..units.len())
        .filter(|&index| !units[index].state().is_gone)
        .filter_map(|index| Some((index, carriers_under(units, index)?)))
        .collect();
    for (index, (depth, carrier)) in passengers {
        let CarrierId::Shot(number) = carrier else {
            continue;
        };
        let shot = shots.iter().find(|shot| shot.number == number && !shot.is_gone());
        match shot {
            Some(shot) => units[index].follow((shot.last_shift(), 0.0)),
            // The others stay on the one that falls.
            None if depth == 1 => units[index].get_off(),
            None => {}
        }
    }
}

/// How many bodies there are under a unit and the lowest of them, if it stands on any.
fn carriers_under(units: &[BattleUnit], index: usize) -> Option<(usize, CarrierId)> {
    let ride_of = |index: usize| units[index].state().ride.map(|ride| ride.carrier);
    let first = ride_of(index)?;
    let carriers = std::iter::successors(Some(first), |carrier| match carrier {
        CarrierId::Unit(unit) => ride_of(unit.0),
        CarrierId::Shot(_) | CarrierId::Solid(_) => None,
    });
    carriers
        .take(units.len())
        .enumerate()
        .last()
        .map(|(place, lowest)| (place + 1, lowest))
}
