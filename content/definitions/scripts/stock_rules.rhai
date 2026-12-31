// What the player owns: the borgs at hand, those put away, the parts of borgs and the forces.
// In the functions that change it, `this` is the campaign the player keeps.

// Limits of what a player can own.
fn stock_limits(screen) {
    screen.definitions("tables").stock
}

// Most things in each list that has places.
fn stock_room(screen) {
    let limits = stock_limits(screen);
    #{ owned: limits.box, stored: limits.warehouse, crystals: limits.crystals }
}

// What the player owns before the first battle.
fn new_stock() {
    #{
        // Borgs at hand, each with its place in the box, its number, its level and its experience.
        owned: [],
        // Borgs put away, with their place in the warehouse.
        stored: [],
        // Parts of borgs that are not whole yet, with their place.
        crystals: [],
        next_number: 1,
        // Forces, with the numbers of their borgs, a force without any borg being free, and the one that fights.
        forces: [],
        force: 0,
        // Colours of the borgs the player has owned and has seen, by their number in the list.
        known: #{ owned: #{}, seen: #{} },
        // Numbers of the stages the player has fought on, which the versus can use.
        stages: [],
        // What waits for the mod that brought it, by the name of the list it comes from.
        aside: #{},
        // Borgs that have been received once, and are not given again.
        prizes: [],
        // The borg that fights alone since its force has lost all the others, with the place of this force, or nothing.
        stand_in: (),
    }
}

// Adds what the player owns lacks when it was kept without places, without every force or without what is known.
fn stock_complete(screen) {
    let limits = stock_limits(screen);
    let knows_borgs = "known" in this;
    this.fill_with(new_stock());
    this.stock_set_aside(screen);
    let room = stock_room(screen);
    for kind in room.keys() {
        for index in 0..this[kind].len() {
            if !("place" in this[kind][index]) {
                this[kind][index].place = stock_free_place(this[kind], room[kind]);
            }
            if !("number" in this[kind][index]) {
                this[kind][index] += #{ number: this.next_number, is_new: false };
                this.next_number += 1;
            }
        }
    }
    this.stock_take_prizes(screen);
    this.forces.pad(limits.forces, #{ name: (), units: [] });
    if !knows_borgs {
        for unit in this.owned + this.stored {
            this.stock_know(screen, unit.borg, unit.colour);
        }
    }
    if this.stages.is_empty() {
        this.stock_find_stages(screen);
    }
}

// Puts aside what no content brings any more, as when a mod is turned off, and takes back what is there again.
fn stock_set_aside(screen) {
    let there = #{ borgs: screen.definitions("borgs").ids, commanders: screen.definitions("commanders").ids };
    let room = stock_room(screen);
    for kind in ["owned", "stored", "crystals", "defeats", "joined", "companions"] {
        if !(kind in this) {
            continue;
        }
        let waiting = if kind in this.aside { this.aside[kind] } else { [] };
        let kept = this[kind].filter(|thing| stock_is_there(there, thing));
        let missing = this[kind].filter(|thing| !stock_is_there(there, thing));
        if waiting.is_empty() && missing.is_empty() {
            continue;
        }
        if kind == "owned" {
            missing = this.stock_with_ranks(missing);
        }
        let returning = [];
        for thing in waiting {
            if !stock_is_there(there, thing) {
                missing.push(thing);
            } else if !(kind in room) || kept.len() + returning.len() < room[kind] {
                // Something else may have taken its place meanwhile.
                if type_of(thing) == "map" && "place" in thing && stock_has_place(kept + returning, thing.place) {
                    thing.remove("place");
                }
                returning.push(thing);
            } else if kind == "owned" {
                // The box is full, and the borg comes back among those put away.
                thing.remove("ranks");
                this.aside.fill_with(#{ stored: [] });
                this.aside.stored.push(thing);
            } else {
                missing.push(thing);
            }
        }
        this[kind] = returning + kept;
        this.aside[kind] = missing;
        if kind == "owned" {
            this.stock_take_ranks(screen);
            this.stock_mend_forces();
        }
    }
}

// Whether the content has what a list of the player names: a borg or a commander.
fn stock_is_there(there, thing) {
    if type_of(thing) == "map" { thing.borg in there.borgs } else { thing in there.commanders }
}

// Whether something is at a place.
fn stock_has_place(things, place) {
    things.some(|thing| "place" in thing && thing.place == place)
}

// Some borgs that leave the box, with their places in the forces.
fn stock_with_ranks(units) {
    for index in 0..units.len() {
        let ranks = [];
        for (force, place) in this.forces {
            let slot = if "number" in units[index] { force.units.index_of(units[index].number) } else { -1 };
            if slot >= 0 {
                ranks.push(#{ force: place, slot: slot, name: force.name });
            }
        }
        units[index].ranks = ranks;
    }
    units
}

// Gives the borgs that are at hand again their places in the forces, as long as there is room.
fn stock_take_ranks(screen) {
    let most = stock_limits(screen).slots;
    let ranks = [];
    for index in 0..this.owned.len() {
        if !("ranks" in this.owned[index]) {
            continue;
        }
        for rank in this.owned[index].ranks {
            ranks.push(rank + #{ number: this.owned[index].number });
        }
        this.owned[index].remove("ranks");
    }
    ranks.sort(|first, second| first.slot - second.slot);
    for rank in ranks {
        if rank.force >= this.forces.len() {
            continue;
        }
        let force = this.forces[rank.force];
        if this.stand_in != () && this.stand_in.force == rank.force {
            if force.units.len() == 1 && force.units[0] == this.stand_in.number {
                force.units = [];
            }
            this.stand_in = ();
        }
        if force.units.len() < most {
            force.units.insert(min(rank.slot, force.units.len()), rank.number);
            force.name = if force.name == () { rank.name } else { force.name };
        }
        this.forces[rank.force] = force;
    }
}

// Gives the player the borgs that are there to be received, each of them once, while there is room for them.
// The campaign of a mode has none of them, since each mode decides what its player owns.
fn stock_take_prizes(screen) {
    if screen.used_part("campaign") != "campaign" {
        return;
    }
    for borg in screen.prizes {
        if !(borg in this.prizes) && this.stock_takes_borgs(screen) {
            this.stock_receive(screen, #{ borg: borg, colour: screen.definitions("borgs")[borg].default_colour });
            this.prizes.push(borg);
        }
    }
}

// Whether a borg can neither be thrown away nor given: the player would never have it again.
fn stock_stays(screen, borg) {
    borg in stock_limits(screen).never_thrown || borg in this.prizes
}

// Takes out of the forces the borgs that are not at hand. The force that fights always has one.
fn stock_mend_forces() {
    let numbers = this.owned.map(|unit| unit.number);
    for force in 0..this.forces.len() {
        let there = [];
        for number in this.forces[force].units {
            if number in numbers {
                there.push(number);
            }
        }
        this.forces[force].units = there;
    }
    if this.force < this.forces.len() && this.forces[this.force].units.is_empty() && !numbers.is_empty() {
        this.forces[this.force].units.push(numbers[0]);
        this.stand_in = #{ force: this.force, number: numbers[0] };
    }
}

// Remembers the stages of the battles the player has fought.
fn stock_find_stages(screen) {
    this.stages = stock_limits(screen).first_stages;
    if !("missions" in this) {
        return;
    }
    for id in this.missions.keys() {
        let kept = this.missions[id];
        if kept.wins + kept.losses > 0 {
            this.stock_know_stage(screen, id);
        }
    }
}

// Remembers the stage of a mission.
fn stock_know_stage(screen, id) {
    let mission = mission_named(screen, id);
    if mission == () {
        return;
    }
    let stage = screen.definitions("stages")[mission.battle.stage];
    if "number" in stage && !(stage.number in this.stages) {
        this.stages.push(stage.number);
    }
}

// The first place nothing takes, or nothing when everything is full.
fn stock_free_place(kept, most) {
    let taken = kept.filter(|thing| "place" in thing).map(|thing| thing.place);
    if taken.len() >= most {
        return;
    }
    taken.sort();
    for (place, index) in taken {
        if place != index {
            return index;
        }
    }
    taken.len()
}

// Whether there is a place left for a borg, at hand or away.
fn stock_takes_borgs(screen) {
    let limits = stock_limits(screen);
    this.owned.len() < limits.box || this.stored.len() < limits.warehouse
}

// Whether there is a place left for a part of a borg.
fn stock_takes_parts(screen) {
    this.crystals.len() < stock_limits(screen).crystals
}

// Adds a borg to those at hand, or to those put away when the box is full, with what it has learnt elsewhere.
// It is lost when both are full.
fn stock_receive(screen, unit) {
    let limits = stock_limits(screen);
    let kept = #{
        number: this.next_number,
        borg: unit.borg,
        colour: unit.colour,
        level: if "level" in unit { unit.level } else { 0 },
        experience: if "experience" in unit { unit.experience } else { 0 },
        is_new: true,
    };
    let place = stock_free_place(this.owned, limits.box);
    if place != () {
        kept.place = place;
        this.owned.push(kept);
    } else {
        place = stock_free_place(this.stored, limits.warehouse);
        if place == () {
            return;
        }
        kept.place = place;
        this.stored.push(kept);
    }
    this.next_number += 1;
    this.stock_know(screen, unit.borg, unit.colour);
}

// Adds a part of a borg, which is lost when there is no place left.
fn stock_receive_part(screen, unit) {
    let place = stock_free_place(this.crystals, stock_limits(screen).crystals);
    if place == () {
        return;
    }
    this.crystals.push(#{
        number: this.next_number,
        borg: unit.borg,
        colour: unit.colour,
        part: unit.part,
        is_new: true,
        place: place,
    });
    this.next_number += 1;
}

// Remembers that the player has owned a borg, and what it becomes with those the player has owned.
fn stock_know(screen, borg, colour) {
    let numbers = screen.definitions("tables").borg_list;
    this.known.owned.stock_mark(numbers, borg, [colour]);
    this.known.seen.stock_mark(numbers, borg, [colour]);
    for union in stock_limits(screen).unions {
        if !(borg in union.borgs) {
            continue;
        }
        let first = this.known.owned.stock_colours(numbers, union.borgs[0]);
        let second = this.known.owned.stock_colours(numbers, union.borgs[1]);
        if !first.is_empty() && !second.is_empty() {
            this.known.owned.stock_mark(numbers, union.makes, first);
            this.known.seen.stock_mark(numbers, union.makes, first);
        }
    }
}

// Remembers that the player has seen a borg in a battle.
fn stock_see(screen, borg, colour) {
    this.known.seen.stock_mark(screen.definitions("tables").borg_list, borg, [colour]);
}

// The colours of a borg in a list of those the player knows, which `this` is.
fn stock_colours(numbers, borg) {
    let number = numbers[borg].to_string();
    if number in this { this[number] } else { [] }
}

// Adds some colours of a borg to a list of those the player knows, which `this` is.
fn stock_mark(numbers, borg, colours) {
    if !(borg in numbers) {
        return;
    }
    let known = this.stock_colours(numbers, borg);
    for colour in colours {
        if !(colour in known) {
            known.push(colour);
        }
    }
    this[numbers[borg].to_string()] = known;
}

// The energy a force takes, nothing standing for an empty slot.
fn stock_cost(screen, units) {
    let borgs = screen.definitions("borgs");
    let cost = 0;
    for unit in units {
        if unit != () {
            cost += borgs[unit.borg].energy_cost[unit.colour];
        }
    }
    cost
}

// How many slots of a force an energy pays for, nothing standing for an empty slot.
fn stock_paid(screen, units, energy) {
    let borgs = screen.definitions("borgs");
    let cost = 0;
    let paid = 0;
    for (unit, slot) in units {
        if unit != () {
            cost += borgs[unit.borg].energy_cost[unit.colour];
        }
        if cost <= energy {
            paid = slot + 1;
        }
        if cost >= energy {
            break;
        }
    }
    paid
}

// The forces that have borgs, by their number from 1, with their cost and what an energy pays for.
fn stock_ready_forces(screen, energy) {
    let forces = [];
    for index in 0..this.forces.len() {
        let units = this.stock_units(index);
        if units.is_empty() {
            continue;
        }
        let name = this.forces[index].name;
        forces.push(#{
            number: index + 1,
            name: if name == () { "" } else { name },
            units: units,
            cost: stock_cost(screen, units),
            paid: stock_paid(screen, units, energy),
        });
    }
    forces
}

// The borgs of a force.
fn stock_units(force) {
    let units = [];
    for number in this.forces[force].units {
        units.push(this.owned.find(|unit| unit.number == number));
    }
    units
}
