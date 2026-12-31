// The forces of those who lead the enemies of a mode.

// A force made of the borgs that a commander has in the campaign, or of any when there is none.
fn commander_squad(screen, commander, dearest, energy, level) {
    let names = [];
    if commander != () {
        for squad in screen.definitions("commanders")[commander].get("squads") ?? [] {
            names += squad;
        }
    }
    let pool = mode_pool(screen).filter(|entry| entry.cost <= dearest);
    let known = pool.filter(|entry| names.contains(entry.borg));
    if known.is_empty() {
        known = pool;
    }
    let squad = [];
    while squad.len() < mode_common(screen).battle.slots {
        let left = energy;
        let paid = known.filter(|entry| entry.cost <= left);
        if paid.is_empty() {
            break;
        }
        let entry = paid[screen.random(paid.len())];
        energy -= entry.cost;
        squad.push(mode_member(screen, entry.borg, level));
    }
    squad
}

// The energy of a squad.
fn squad_energy(screen, squad) {
    let energy = 0;
    for unit in squad {
        energy += member_cost(screen, unit);
    }
    energy
}
