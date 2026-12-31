// What the player owns, as the garage changes it.
// In these functions, `this` is the garage. A number that is 0 stands for no borg.

// Takes the stock that is given, or what the player keeps, or what a campaign starts with when there is none.
fn garage_take_stock(screen) {
    let kept = if "stock" in screen.arguments { screen.arguments.stock } else { screen.saved("campaign") };
    if kept == () {
        let rules = screen.definitions("screens")[screen.values.campaign].values.rules;
        kept = new_campaign(screen, rules, 0, ());
        kept.is_begun = false;
    } else {
        kept.stock_complete(screen);
    }
    this.kept = kept;
    let limits = stock_limits(screen);
    let first_new = kept.next_number - limits.news;
    for kind in ["owned", "stored", "crystals"] {
        for index in 0..this.kept[kind].len() {
            if this.kept[kind][index].number < first_new {
                this.kept[kind][index].is_new = false;
            }
        }
    }
    // The slots of every force, those without any borg included.
    this.forces = [];
    for force in kept.forces {
        let slots = force.units;
        slots.pad(limits.slots, 0);
        this.forces.push(#{ name: force.name, slots: slots });
    }
    this.force = kept.force;
    this.carried = 0;
    // Whether the hand has reached out of the box.
    this.memory_is_open = false;
    this.garage_fill_cells(limits.box);
}

// Finds the borg of each cell of the box.
fn garage_fill_cells(count) {
    this.cells = [];
    this.cells.pad(count, 0);
    for unit in this.kept.owned {
        this.cells[unit.place] = unit.number;
    }
}

// The borg at hand that has a number, or nothing.
fn garage_unit(number) {
    if this.memory_is_open {
        return this.memory_unit(number);
    }
    if number > 0 {
        this.kept.owned.find(|unit| unit.number == number)
    }
}

// Position of the borg that has a number among those at hand.
fn garage_index(number) {
    this.kept.owned.index_of(|unit| unit.number == number)
}

// Whether a borg is in the force that is shown.
fn garage_is_in_force(number) {
    if this.memory_is_open {
        return number > 0 && this.memory_is_marked(number - 1, this.force);
    }
    number > 0 && number in this.forces[this.force].slots
}

// The borgs of the slots of a force, up to the first one, nothing standing for the empty ones.
fn garage_slot_units(force) {
    let units = [];
    for number in this.forces[force].slots {
        units.push(this.garage_unit(number));
    }
    units
}

// Whether a force has no borg.
fn garage_is_empty(force) {
    this.forces[force].slots.all(|number| number == 0)
}

// Puts two cells of the box in the place of each other.
fn garage_swap_cells(first, second) {
    for (cell, other) in [first, second] {
        let number = this.cells[if other == 0 { second } else { first }];
        if number > 0 {
            this.kept.owned[this.garage_index(number)].place = cell;
        }
    }
    let number = this.cells[first];
    this.cells[first] = this.cells[second];
    this.cells[second] = number;
}

// Marks a borg as known.
fn garage_look_at(number) {
    if this.memory_is_open {
        this.memory_look_at(number - 1);
    } else if number > 0 {
        this.kept.owned[this.garage_index(number)].is_new = false;
    }
}

// Takes a borg out of every force.
fn garage_leave_forces(number) {
    for force in 0..this.forces.len() {
        for slot in 0..this.forces[force].slots.len() {
            if this.forces[force].slots[slot] == number {
                this.forces[force].slots[slot] = 0;
            }
        }
    }
}

// Puts a borg at hand away. It keeps its number, its level and its experience.
fn garage_store(screen, number) {
    let place = stock_free_place(this.kept.stored, stock_limits(screen).warehouse);
    if place == () {
        return;
    }
    let unit = this.kept.owned.remove(this.garage_index(number));
    this.cells[unit.place] = 0;
    unit.place = place;
    this.kept.stored.push(unit);
    this.garage_leave_forces(number);
}

// Takes a borg out of the warehouse.
fn garage_retrieve(screen, number) {
    let place = stock_free_place(this.kept.owned, stock_limits(screen).box);
    if place == () {
        return;
    }
    let unit = this.kept.stored.remove(this.kept.stored.index_of(|unit| unit.number == number));
    unit.place = place;
    this.kept.owned.push(unit);
    this.cells[place] = number;
}

// Throws a borg at hand away.
fn garage_discard(number) {
    let unit = this.kept.owned.remove(this.garage_index(number));
    this.cells[unit.place] = 0;
    this.garage_leave_forces(number);
}

// Whether some force has no borg.
fn garage_has_room() {
    for force in 0..this.forces.len() {
        if this.garage_is_empty(force) {
            return true;
        }
    }
    false
}

// Copies the force that is shown to the first empty one, without its name, and tells which one it is, or nothing.
fn garage_copy_force() {
    for force in 0..this.forces.len() {
        if this.garage_is_empty(force) {
            this.forces[force].slots = this.forces[this.force].slots;
            return force;
        }
    }
}

// Takes every borg out of the force that is shown.
fn garage_disband_force() {
    for slot in 0..this.forces[this.force].slots.len() {
        this.forces[this.force].slots[slot] = 0;
    }
}

// Whether no force has any borg.
fn garage_has_no_force() {
    for force in 0..this.forces.len() {
        if !this.garage_is_empty(force) {
            return false;
        }
    }
    true
}

// Writes the forces back into the stock: a force without a name takes the usual one, with its own letter.
fn garage_write_forces(screen) {
    let usual = screen.translate(screen.definitions("tables").force_name.rows[0].text);
    let last = usual.len() - 1;
    for index in 0..this.forces.len() {
        let force = this.forces[index];
        let units = force.slots.filter(|number| number > 0);
        let name = force.name;
        if units.is_empty() {
            name = ();
        } else if name == () || name == "" {
            name = usual.sub_string(0, last) + (usual[last].to_int() + index).to_letter();
        }
        this.kept.forces[index] = #{ name: name, units: units };
    }
    this.kept.force = this.force;
}
