// The borgs of a player, seen as a force: the disk where they stand, and what they cost together.

// A squad as the view of a force wants it, its number being the one of the battle to come.
fn squad_force(screen, squad, number, name) {
    let borgs = screen.definitions("borgs");
    let cost = 0;
    for unit in squad {
        cost += borgs[unit.borg].energy_cost[unit.colour];
    }
    #{ number: number, name: name, units: squad, cost: cost }
}
