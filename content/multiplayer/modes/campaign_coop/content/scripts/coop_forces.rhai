// What the players of the campaign can fight with.
// In the functions that change something, `this` is the whole screen.

// The force the first player has chosen, then those of the others: the characters and the forces of the campaign.
fn coop_brought(screen) {
    let request = screen.arguments;
    let kept = screen.saved("campaign");
    let borgs = screen.definitions("borgs");
    let file = brought_file(screen, kept);
    let own = kept.forces[kept.force].name;
    let squad = request.squad.map(|unit| coop_unit(borgs, unit.borg, unit.colour, unit.level));
    [
        #{ forces: [coop_force(kept.force + 1, if own == () { "" } else { own }, squad)], owned: [] },
        #{ forces: coop_characters(screen, kept) + file.forces, owned: file.owned },
    ]
}

// The characters a player can be: the ally of the battle, then those who have joined, with their borgs of the moment.
fn coop_characters(screen, kept) {
    let request = screen.arguments;
    let borgs = screen.definitions("borgs");
    let commanders = screen.definitions("commanders");
    let mission = mission_named(screen, request.mission);
    let colour = stock_limits(screen).colours[0];
    let numbers = if request.ally == 0 { [] } else { [request.ally] };
    for number in kept.campaign_partners(screen, campaign_values(screen).rules, mission) {
        if number != 0 && !numbers.contains(number) {
            numbers.push(number);
        }
    }
    let characters = [];
    for number in numbers {
        let squad = if number == request.ally { request.ally_squad } else { kept.campaign_squad_of(screen, number) };
        let units = squad.map(|borg| coop_unit(borgs, borg, colour, 0));
        let name = screen.translate(commanders[battle_commander(number)].name);
        characters.push(coop_force((), name, units) + #{ commander: number });
    }
    characters
}

// What the map of the campaign knows of its characters.
fn campaign_values(screen) {
    screen.definitions("screens").campaign.values
}

fn coop_unit(borgs, borg, colour, level) {
    #{ borg: borg, colour: colour, level: level, cost: borgs[borg].energy_cost[colour] }
}

// A force that costs nothing more, all its borgs being there for the battle.
fn coop_force(number, name, units) {
    let cost = 0;
    for unit in units {
        cost += unit.cost;
    }
    #{ number: number, name: name, units: units, cost: cost, is_paid: true }
}

// The force of a player, or nothing when it is drawn at random.
fn coop_chosen(place) {
    let choice = this.choices[place];
    if choice.force != () {
        this.brought[choice.file].forces[choice.force]
    }
}

// The number of the character a player is, or nothing.
fn coop_character(place) {
    let force = this.coop_chosen(place);
    if force != () && "commander" in force {
        force.commander
    }
}

// Goes to another force, past the characters the others are.
fn coop_moves(screen, sounds, port, place) {
    let step = repeated_step(port, "left", "right", this.repeat);
    if step != 0 {
        this.coop_goes(place, step);
        screen.sound(sounds.move);
    }
}

fn coop_goes(place, step) {
    let count = this.brought[this.choices[place].file].forces.len();
    loop {
        this.choices[place].force = force_after(this.choices[place].force, step, count);
        if !this.coop_is_taken(place) {
            return;
        }
    }
}

// Whether another player already is the character of this one.
fn coop_is_taken(place) {
    let character = this.coop_character(place);
    if character == () {
        return false;
    }
    for other in 0..this.choices.len() {
        if other != place && this.choices[other].state != "away" && this.coop_character(other) == character {
            return true;
        }
    }
    false
}

// How many borgs of the force of a player fight.
fn coop_paid(screen, place) {
    let force = this.coop_chosen(place);
    if force == () {
        0
    } else if "is_paid" in force {
        force.units.len()
    } else {
        brought_paid(force.units, screen.arguments.energy, screen.values.forces.share)
    }
}

// The borgs a player fights with.
fn coop_squad(screen, place) {
    let settings = screen.values.forces;
    let force = this.coop_chosen(place);
    let units = if force == () {
        drawn_squad(screen, [this.brought[this.choices[place].file].owned], screen.arguments.energy, settings.share, settings.most_units)
    } else {
        force.units.extract(0, this.coop_paid(screen, place))
    };
    units.map(|unit| #{ borg: unit.borg, colour: unit.colour, level: unit.level })
}

// What tells the force of a player again: a character has no number.
fn coop_kept(place) {
    let force = this.coop_chosen(place);
    #{
        is_random: force == (),
        number: if force != () { force.number },
        character: this.coop_character(place),
    }
}

// The position of the force a player had, or of the first one when it is not there any more.
fn coop_force_index(kept) {
    if kept.is_random {
        return;
    }
    let character = if "character" in kept { kept.character };
    let number = kept.number;
    let index = this.brought[1].forces.index_of(|force| {
        if character != () {
            "commander" in force && force.commander == character
        } else {
            !("commander" in force) && force.number == number
        }
    });
    max(index, 0)
}
