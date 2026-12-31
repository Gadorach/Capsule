// What players bring to a battle they choose: the borgs, the forces and the stages of the files they load.

// The campaign that one of the saves keeps, or nothing.
fn brought_campaign(screen, number) {
    let save = screen.saves[number];
    let campaign = save.saved("campaign");
    if campaign != () {
        campaign.name = told_name(screen, campaign.name, number);
    }
    campaign
}

// What a save keeps, or what a player starts with when it is nothing.
fn brought_stock(screen, kept) {
    if kept == () {
        let rules = screen.definitions("screens")[screen.values.campaign].values.rules;
        return new_campaign(screen, rules, 0, ());
    }
    kept.stock_complete(screen);
    kept
}

// Reads what a player brings, or what one starts with when there is nothing.
fn brought_file(screen, stock) {
    let kept = brought_stock(screen, stock);
    let borgs = screen.definitions("borgs");
    let units = #{};
    let owned = [];
    for unit in kept.owned {
        let brought = #{
            borg: unit.borg,
            colour: unit.colour,
            level: unit.level,
            cost: borgs[unit.borg].energy_cost[unit.colour],
        };
        units[unit.number.to_string()] = brought;
        owned.push(brought);
    }
    let forces = [];
    for (force, index) in kept.forces {
        if force.units.is_empty() {
            continue;
        }
        let members = force.units.map(|number| units[number.to_string()]);
        let cost = 0;
        for unit in members {
            cost += unit.cost;
        }
        forces.push(#{
            number: index + 1,
            name: if force.name == () { "" } else { force.name },
            units: members,
            cost: cost,
        });
    }
    #{ name: kept.name, owned: owned, forces: forces, stages: kept.stages, spare: spare_unit(screen, kept.stored) }
}

// The borg that fights when nothing at hand is paid for: a leader among those put away, or a new one.
fn spare_unit(screen, stored) {
    let limits = stock_limits(screen);
    let spare = limits.spare;
    let best = #{ borg: spare.usual, colour: limits.colours[0], level: 0 };
    let first = limits.colours.len();
    for unit in stored {
        let colour = limits.colours.index_of(unit.colour);
        if unit.borg == spare.first && colour == 0 {
            return unit;
        }
        if unit.borg == spare.usual && colour < first {
            best = unit;
            first = colour;
        }
    }
    best
}

// How many borgs of a force an energy pays for. A borg of the machine costs a share of its energy.
fn brought_paid(units, energy, share) {
    let cost = 0;
    for (unit, slot) in units {
        cost += brought_cost(unit, share);
        if cost > energy {
            return slot;
        }
    }
    units.len()
}

fn brought_cost(unit, share) {
    unit.cost * share[0] / share[1]
}

// Draws borgs among those of every file, each of them once, as long as the energy pays for one of the file drawn.
fn drawn_squad(screen, files, energy, share, most) {
    let squad = [];
    while squad.len() < most {
        let file = screen.random(files.len());
        let known = [];
        for (unit, index) in files[file] {
            if brought_cost(unit, share) <= energy {
                known.push(index);
            }
        }
        if known.is_empty() {
            break;
        }
        let index = known[screen.random(known.len())];
        let unit = files[file].remove(index);
        energy -= brought_cost(unit, share);
        squad.push(unit);
    }
    squad
}
