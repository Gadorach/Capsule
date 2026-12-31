// What the hand does once it has taken an empty cell, as the original does: it holds the place before the first cell of
// the box, which is the end of the last force, and what it moves is read and written there as if it were a borg.
// In these functions, `this` is the garage. What the player owns is in `memory` until something else than the hand needs
// it, and a borg has the number of its place in the box plus 1, 0 standing for the place before the first cell.

// Whether the hand can take an empty cell.
fn memory_is_reached(screen) {
    this.cell >= 0 && this.hovered == 0 && screen.definitions("additions").twentieth_force.is_on
}

// Lays out what the player owns as the original does.
fn memory_open(screen) {
    let settings = screen.definitions("tables").stock_memory;
    let limits = stock_limits(screen);
    let box = #{ first: this.forces.len() * settings.force.size, size: settings.box.size, news: settings.box.news, forces: settings.box.forces };
    let warehouse = settings.warehouse;
    warehouse.first = max(warehouse.first, box.first + this.cells.len() * box.size);
    let crystals = settings.crystals;
    crystals.first = max(crystals.first, warehouse.first + limits.warehouse * warehouse.size);
    // The borgs that are not of the disc, in the order of their numbers, and all those there are.
    let others = [];
    let known = #{};
    for id in screen.definitions("borgs").ids {
        known[id] = true;
        if disc_number(settings, id) == () {
            others.push(id);
        }
    }
    this.memory_layout = #{
        settings: settings,
        force: settings.force,
        box: box,
        warehouse: warehouse,
        crystals: crystals,
        warehouse_places: limits.warehouse,
        crystal_places: limits.crystals,
        colours: limits.colours,
        others: others,
        known: known,
    };
    this.memory = [];
    this.memory.pad(crystals.first + limits.crystals * crystals.size, 0);
    for part in [[box, this.cells.len()], [warehouse, limits.warehouse], [crystals, limits.crystals]] {
        for place in 0..part[1] {
            this.memory[part[0].first + place * part[0].size] = -1;
        }
    }
    let places = #{};
    for unit in this.kept.owned {
        places[unit.number.to_string()] = unit.place;
        this.memory_keep_borg(box.first + unit.place * box.size, unit);
    }
    for unit in this.kept.stored {
        this.memory_keep_borg(warehouse.first + unit.place * warehouse.size, unit);
    }
    for crystal in this.kept.crystals {
        this.memory_keep_crystal(crystals.first + crystal.place * crystals.size, crystal);
    }
    for force in 0..this.forces.len() {
        for (number, slot) in this.forces[force].slots {
            let place = if number > 0 { places[number.to_string()] } else { -1 };
            this.memory[this.memory_slot(force, slot)] = place;
            if place >= 0 {
                this.memory_mark(place, force, true);
            }
        }
    }
    this.memory_is_open = true;
    this.memory_show(screen);
}

// Gives the player back what the memory holds: what is no borg any more is lost, as are the slots of the forces that
// show something else than a borg of the box.
fn memory_close(screen) {
    let layout = this.memory_layout;
    this.memory_is_open = false;
    let taken = #{};
    this.kept.owned = [];
    for place in 0..this.cells.len() {
        let unit = this.memory_borg(layout.box.first + place * layout.box.size);
        this.cells[place] = if unit == () { 0 } else { this.memory_give_back("owned", unit, place, taken) };
    }
    this.kept.stored = [];
    for place in 0..layout.warehouse_places {
        let unit = this.memory_borg(layout.warehouse.first + place * layout.warehouse.size);
        if unit != () {
            this.memory_give_back("stored", unit, place, taken);
        }
    }
    this.kept.crystals = [];
    for place in 0..layout.crystal_places {
        let crystal = this.memory_crystal(layout.crystals.first + place * layout.crystals.size);
        if crystal != () {
            this.memory_give_back("crystals", crystal, place, taken);
        }
    }
    for force in 0..this.forces.len() {
        for slot in 0..this.forces[force].slots.len() {
            this.forces[force].slots[slot] = this.memory_cell(this.memory[this.memory_slot(force, slot)]);
        }
    }
    this.carried = this.memory_cell(this.carried - 1);
    this.hovered = this.memory_cell(this.hovered - 1);
    this.memory = [];
    this.memory_layout = ();
    this.balloon.number = 0;
    this.desk_refresh(screen);
}

// Gives a thing back, with a number of its own, which is told.
fn memory_give_back(kind, thing, place, taken) {
    if thing.number < 1 || thing.number >= this.kept.next_number || thing.number.to_string() in taken {
        thing.number = this.kept.next_number;
        this.kept.next_number += 1;
    }
    taken[thing.number.to_string()] = true;
    thing.place = place;
    this.kept[kind].push(thing);
    thing.number
}

// The number of the borg of a cell, or 0 for anything else.
fn memory_cell(place) {
    if place >= 0 && place < this.cells.len() { this.cells[place] } else { 0 }
}

// Shows what the memory holds, after a change that can put other borgs under the same numbers.
fn memory_show(screen) {
    this.balloon.number = 0;
    this.kept.owned = [];
    for place in 0..this.cells.len() {
        this.cells[place] = if this.memory_is_there(place) { place + 1 } else { 0 };
        let unit = this.memory_unit(place + 1);
        if unit != () {
            this.kept.owned.push(unit);
        }
    }
    for force in 0..this.forces.len() {
        for slot in 0..this.forces[force].slots.len() {
            let place = this.memory[this.memory_slot(force, slot)];
            this.forces[force].slots[slot] = if place >= 0 && this.memory_is_there(place) { place + 1 } else { 0 };
        }
    }
    this.desk_refresh(screen);
}

// The free hand takes what is under it.
fn memory_take(screen, sounds) {
    let place = this.hovered - 1;
    if this.slot >= 0 {
        if place < 0 {
            return;
        }
        this.memory_mark(place, this.force, false);
        this.memory[this.memory_slot(this.force, this.slot)] = -1;
        this.memory_count(this.force);
    } else if this.cell < 0 || this.memory_is_marked(place, this.force) {
        return;
    }
    this.memory_hold(screen, sounds, place);
}

// The hand that holds something puts it under it.
fn memory_put(screen, sounds) {
    let held = this.carried - 1;
    if this.cell >= 0 {
        if this.cell == held {
            this.memory_release(screen, sounds);
            return;
        }
        this.memory_swap(held, this.cell);
        if !this.memory_is_there(held) || this.memory_is_marked(held, this.force) {
            this.memory_release(screen, sounds);
        } else {
            this.memory_hold(screen, sounds, held);
        }
    } else if this.slot >= 0 && !this.memory_is_marked(held, this.force) {
        let other = this.hovered - 1;
        let slot = this.memory_slot(this.force, this.slot);
        if held >= 0 && (other >= 0 || this.memory[slot] < 0) {
            if other >= 0 {
                this.memory_mark(other, this.force, false);
            }
            this.memory[slot] = held;
            this.memory_mark(held, this.force, true);
        }
        this.memory_count(this.force);
        if other < 0 {
            this.memory_release(screen, sounds);
        } else {
            this.memory_hold(screen, sounds, other);
        }
    }
}

// The hand holds a place, whose borg is known from now on.
fn memory_hold(screen, sounds, place) {
    this.carried = place + 1;
    this.state = "carrying";
    this.garage_look_at(this.carried);
    this.memory_show(screen);
    screen.sound(sounds.accept);
}

// Marks the borg of a place as known.
fn memory_look_at(place) {
    let box = this.memory_layout.box;
    if place >= 0 && this.memory_is_there(place) {
        let index = box.first + place * box.size + box.news;
        this.memory_set(index, this.memory_at(index) & 0xff);
    }
}

fn memory_release(screen, sounds) {
    this.carried = 0;
    this.state = "free";
    this.memory_show(screen);
    screen.sound(sounds.accept);
}

// Puts two places in the place of each other, the forces of their borgs following them.
fn memory_swap(first, second) {
    let box = this.memory_layout.box;
    for index in 0..box.size {
        let one = box.first + first * box.size + index;
        let other = box.first + second * box.size + index;
        let kept = this.memory_at(one);
        this.memory_set(one, this.memory_at(other));
        this.memory_set(other, kept);
    }
    // A slot that has just changed has the highest bit, so that it does not change again.
    for move in [[first, second], [second, first]] {
        let from = move[0];
        let to = move[1];
        if !this.memory_is_there(to) {
            continue;
        }
        for force in 0..this.forces.len() {
            if !this.memory_is_marked(to, force) {
                continue;
            }
            for slot in 0..this.forces[force].slots.len() {
                let slot = this.memory_slot(force, slot);
                if this.memory[slot] == from {
                    this.memory[slot] = short(to | 0x8000);
                    break;
                }
            }
        }
    }
    for force in 0..this.forces.len() {
        for slot in 0..this.forces[force].slots.len() {
            let slot = this.memory_slot(force, slot);
            if this.memory[slot] < -1 {
                this.memory[slot] = this.memory[slot] & 0x7fff;
            }
        }
    }
}

// Empties the slots of a force that have no borg.
fn memory_count(force) {
    for slot in 0..this.forces[force].slots.len() {
        let slot = this.memory_slot(force, slot);
        let place = this.memory[slot];
        if place >= 0 && !this.memory_is_there(place) {
            this.memory[slot] = -1;
        }
    }
}

// Where a slot of a force is.
fn memory_slot(force, slot) {
    let layout = this.memory_layout.force;
    force * layout.size + layout.slots + slot
}

// What is somewhere, which is 0 after everything the player owns.
fn memory_at(index) {
    if index < this.memory.len() { this.memory[index] } else { 0 }
}

fn memory_set(index, value) {
    if index < this.memory.len() {
        this.memory[index] = value;
    }
}

// Whether a place has a borg.
fn memory_is_there(place) {
    let box = this.memory_layout.box;
    this.memory_at(box.first + place * box.size) >= 0
}

// Where the forces of a place are, and the bit of one of them.
fn memory_force_bit(place, force) {
    let box = this.memory_layout.box;
    #{ index: box.first + place * box.size + box.forces + 1 - force / 16, bit: 1 << (force % 16) }
}

// Whether a place says that its borg is in a force.
fn memory_is_marked(place, force) {
    let mark = this.memory_force_bit(place, force);
    (this.memory_at(mark.index) & mark.bit) != 0
}

fn memory_mark(place, force, is_in) {
    if this.memory_is_marked(place, force) != is_in {
        let mark = this.memory_force_bit(place, force);
        this.memory_set(mark.index, short(this.memory_at(mark.index) ^ mark.bit));
    }
}

// The borg that has a number, or nothing when nothing of the content is there.
fn memory_unit(number) {
    if number < 1 {
        return;
    }
    let box = this.memory_layout.box;
    let unit = this.memory_borg(box.first + (number - 1) * box.size);
    if unit == () {
        return;
    }
    unit.number = number;
    unit.place = number - 1;
    unit
}

fn memory_borg(first) {
    let borg = this.memory_name(this.memory_at(first));
    if borg == () {
        return;
    }
    let shift = this.memory_layout.settings.shift;
    let looks = this.memory_at(first + 1);
    // The level has a sign.
    let level = short((looks & 0xff) << shift) >> shift;
    #{
        number: this.memory_long(first + 2),
        borg: borg,
        colour: this.memory_colour(looks >> shift & 0xff),
        level: level,
        experience: this.memory_long(first + 4),
        is_new: (this.memory_at(first + 6) >> shift & 0xff) != 0,
    }
}

fn memory_crystal(first) {
    let borg = this.memory_name(this.memory_at(first));
    if borg == () {
        return;
    }
    let shift = this.memory_layout.settings.shift;
    let looks = this.memory_at(first + 1);
    #{
        number: this.memory_long(first + 2),
        borg: borg,
        colour: this.memory_colour(looks & 0xff),
        part: looks >> shift & 0xff,
        is_new: (this.memory_at(first + 4) >> shift & 0xff) != 0,
    }
}

fn memory_keep_borg(first, unit) {
    let shift = this.memory_layout.settings.shift;
    this.memory_keep_start(first, unit, unit.level & 0xff | this.memory_layout.colours.index_of(unit.colour) << shift);
    this.memory_keep_long(first + 4, unit.experience);
    this.memory[first + 6] = if unit.is_new { 1 << shift } else { 0 };
}

fn memory_keep_crystal(first, crystal) {
    let shift = this.memory_layout.settings.shift;
    this.memory_keep_start(first, crystal, crystal.part << shift | this.memory_layout.colours.index_of(crystal.colour));
    this.memory[first + 4] = if crystal.is_new { 1 << shift } else { 0 };
}

// What starts the record of a borg and the one of a part of a borg.
fn memory_keep_start(first, thing, looks) {
    let layout = this.memory_layout;
    let number = disc_number(layout.settings, thing.borg);
    this.memory[first] = if number != () { number } else { layout.settings.other_borgs + layout.others.index_of(thing.borg) };
    this.memory[first + 1] = short(looks);
    this.memory_keep_long(first + 2, thing.number);
}

fn memory_colour(position) {
    let colours = this.memory_layout.colours;
    colours[position % colours.len()]
}

// The borg that has a number of the disc or of the others, or nothing without any.
fn memory_name(number) {
    let layout = this.memory_layout;
    let settings = layout.settings;
    if number < 0 {
        return;
    }
    if number >= settings.other_borgs {
        let position = number - settings.other_borgs;
        return if position < layout.others.len() { layout.others[position] };
    }
    let digits = to_hex(number);
    while digits.len() < settings.digits {
        digits = "0" + digits;
    }
    let name = settings.prefix + digits;
    if name in layout.known { name }
}

// A number of thirty-two bits, which has a sign.
fn memory_long(index) {
    this.memory_at(index) << 16 | this.memory_at(index + 1) & 0xffff
}

fn memory_keep_long(index, value) {
    this.memory[index] = short(value >> 16);
    this.memory[index + 1] = short(value);
}

// The number the disc gives a borg, which ends its name, or nothing for the other borgs.
fn disc_number(settings, borg) {
    let start = settings.prefix.len();
    if borg.len() != start + settings.digits || !borg.starts_with(settings.prefix) {
        return;
    }
    let digits = borg.sub_string(start);
    let number = 0;
    for digit in digits.to_chars() {
        let value = "0123456789abcdef".index_of(digit);
        if value < 0 {
            return;
        }
        number = number * 16 + value;
    }
    number
}

// The sixteen last bits of a number, the first of them being its sign.
fn short(value) {
    let low = value & 0xffff;
    if low > 0x7fff { low - 0x10000 } else { low }
}
