use std::cmp::Reverse;

use capsule_content::library::ContentLibrary;
use rhai::{Array, Dynamic, INT, Map};

use crate::game::memory::{list, number, word};

/// Most borgs in a force.
const MOST_BORGS: usize = 30;

/// The campaign of a player who has put his best borgs in the force that fights, or nothing when they are already there.
///
/// Those that cost the most come first, as long as the energy of the player pays for them.
pub(super) fn with_best_force(campaign: &Dynamic, library: &ContentLibrary) -> Option<Dynamic> {
    let mut owned = list(campaign, &["owned"]);
    owned.sort_by_cached_key(|unit| {
        (
            Reverse(cost(unit, library)),
            Reverse(number(unit, &["level"])),
            number(unit, &["number"]),
        )
    });
    let mut energy = number(campaign, &["energy"]);
    let mut units = Vec::new();
    for unit in &owned {
        let cost = cost(unit, library);
        if cost <= energy && units.len() < MOST_BORGS {
            energy -= cost;
            units.push(number(unit, &["number"]));
        }
    }
    let force = number(campaign, &["force"]).to_string();
    let current = list(campaign, &["forces", &force, "units"]);
    let current = current.iter().filter_map(|unit| unit.as_int().ok());
    if units.is_empty() || current.eq(units.iter().copied()) {
        return None;
    }
    let mut campaign: Map = campaign.flatten_clone().try_cast()?;
    let mut forces: Array = campaign.get("forces")?.flatten_clone().try_cast()?;
    let place = forces.get_mut(force.parse::<usize>().ok()?)?;
    let mut force: Map = place.flatten_clone().try_cast()?;
    let units: Array = units.into_iter().map(Dynamic::from).collect();
    force.insert("units".into(), units.into());
    *place = force.into();
    campaign.insert("forces".into(), forces.into());
    Some(campaign.into())
}

/// Energy a borg of the player takes.
fn cost(unit: &Dynamic, library: &ContentLibrary) -> INT {
    let borg = word(unit, &["borg"]).parse().ok();
    let borg = borg.and_then(|borg| library.borgs.get(&borg));
    let cost = borg.and_then(|borg| borg.energy_cost.get(&word(unit, &["colour"])));
    cost.copied().unwrap_or_default().into()
}
