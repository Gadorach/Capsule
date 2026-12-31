// The ring of a force: its slots, its limit and its energy.
// In the functions that change it, `this` is the garage, or the ring for those named `one_ring`.

fn ring_open(screen) {
    let tables = screen.definitions("tables");
    let angles = tables.garage_ring_angles.rows.map(|row| row.angle);
    this.ring_radii = tables.garage_ring_radii.rows.map(|row| row.radius);
    this.ring_angles = angles;
    this.ring_links = tables.garage_ring_links.rows;
    this.ring_layer = desk_layer(screen);
    // The ring goes with the bottom of a high picture, and with the right side of a wide one.
    this.ring_layer.hold = screen.values.ring.hold;
    // Ticks left before the ring has turned to the next slot, and before the other force is there.
    this.ring_moving = 0;
    this.ring_turning = 0;
    // First slot, and the one before the last turn.
    this.ring_first = 0;
    this.ring_last_first = 0;
    this.hides_ring = false;
    this.ring_x = 0.0;
    this.ring_tick = 0;
    this.old_ring = ();
}

// Makes the ring of the force that is shown, once the layer in front of the camera is there.
fn ring_make(screen, side) {
    let settings = screen.values.ring;
    let ring = #{ force: this.force, side: side, parts: [], slots: [], links: [], panels: [], digits: [], key: () };
    let layer = this.ring_layer;
    for part in settings.parts {
        ring.parts.push(put_straight(layer, "deck", part.piece, settings.place));
    }
    let written = (this.force + 1).to_string();
    for (letter, place) in written.to_chars() {
        let digit = put_straight(layer, "deck", settings.number.piece, settings.place);
        digit.look = parse_int(letter.to_string());
        ring.digits.push(#{ actor: digit, place: settings.number.places[place], alone: if written.len() == 1 { settings.number.alone } else { 0.0 } });
    }
    for slot in 0..this.forces[this.force].slots.len() {
        ring.slots.push(new_slot(layer, settings.slot, slot + 1));
    }
    if this.limit >= 0 {
        for link in 0..settings.links.count {
            ring.links.push(put_straight(layer, "deck", settings.links.piece, settings.place));
        }
    }
    let energy = screen.values.energy;
    for (panel, index) in energy.panels {
        if index == 0 || this.limit >= 0 {
            ring.panels.push(new_panel(this.front_layer.held(energy.hold), energy, panel, this.limit < 0));
        }
    }
    ring.shift = energy.far;
    this.ring = ring;
    this.ring_name(screen);
    this.ring_fill(screen);
}

// A slot, whose parts are drawn over one another.
fn new_slot(layer, settings, number) {
    let slot = #{ icon: (), borg: (), digits: [] };
    slot.base = put_straight(layer, "deck", settings.base.piece, [0.0, 0.0, 0.0]);
    slot.glow = put_straight(layer, "deck", settings.glow.piece, [0.0, 0.0, 0.0]);
    slot.glow.visible = false;
    slot.limit = put_straight(layer, "deck", settings.limit.piece, [0.0, 0.0, 0.0]);
    slot.limit.visible = false;
    slot.plate = put_straight(layer, "deck", settings.plate.piece, [0.0, 0.0, 0.0]);
    slot.plate.leans_to_camera = true;
    // What tells of a slot goes over the slot, which it would sink in.
    slot.plate.is_over_all = true;
    let written = number.to_string();
    let alone = if written.len() == 1 { settings.number.alone } else { 0.0 };
    for (letter, place) in written.to_chars() {
        let digit = put_straight(layer, "deck", settings.number.piece, [0.0, 0.0, 0.0]);
        digit.look = parse_int(letter.to_string());
        digit.leans_to_camera = true;
        digit.is_over_all = true;
        slot.digits.push(#{ actor: digit, place: settings.number.places[place], alone: alone });
    }
    slot
}

// One of the numbers of the energy.
fn new_panel(layer, energy, settings, is_alone) {
    let height = if is_alone { energy.lower } else { 0.0 };
    let place = [settings.place[0], settings.place[1] + height, settings.place[2]];
    let panel = #{ place: place, digits: [] };
    panel.label = put_straight(layer, "deck", settings.label.piece, place);
    panel.plate = put_straight(layer, "deck", settings.plate.piece, place);
    panel.places = [settings.label.place, settings.plate.place];
    for index in 0..energy.digits.count {
        panel.digits.push(put_straight(layer, "deck", settings.digit.piece, place));
        panel.places.push([settings.digit.first + energy.digits.step * index, 0.0, settings.digit.depth]);
    }
    panel
}

// Writes the name of the force that is shown on its ring, and on the one that leaves.
fn ring_name(screen) {
    let settings = screen.values.ring.name;
    let name = this.forces[this.force].name;
    for ring in [this.ring, this.old_ring] {
        if ring == () {
            continue;
        }
        if "name" in ring {
            ring.name.write(if name == () { "" } else { name });
            fit_name(ring.name, settings, settings.room);
        } else {
            let text = this.ring_layer.write("messages", if name == () { "" } else { name });
            text.stance = "lying";
            text.x = settings.place[0];
            text.y = settings.place[1];
            text.z = settings.place[2];
            text.colour = settings.colour;
            fit_name(text, settings, settings.room);
            this.ring.name = text;
        }
    }
}

// Shows the borgs of the force and its energy after a change.
fn ring_fill(screen) {
    let settings = screen.values.ring.slot.icon;
    let borgs = screen.definitions("borgs");
    let units = this.garage_slot_units(this.force);
    let cost = stock_cost(screen, units);
    let has_changed = false;
    this.first_out = if this.limit >= 0 { stock_paid(screen, units, this.limit) } else { -1 };
    for (unit, slot) in units {
        let borg = if unit != () { unit.borg };
        if this.ring.slots[slot].borg == borg {
            continue;
        }
        if this.ring.slots[slot].icon != () {
            this.ring_layer.remove(this.ring.slots[slot].icon);
            this.ring.slots[slot].icon = ();
        }
        if borg != () && "icon" in borgs[borg] {
            let icon = this.ring_layer.picture(borgs[borg].icon);
            icon.size = settings.size;
            icon.leans_to_camera = true;
            icon.is_over_all = true;
            this.ring.slots[slot].icon = icon;
        }
        this.ring.slots[slot].borg = borg;
        has_changed = true;
    }
    if has_changed {
        this.ring_order();
    }
    this.ring.placed = ();
    let energy = screen.values.energy;
    let left = this.limit - cost;
    for (panel, index) in this.ring.panels {
        let number = switch index { 0 => cost, 1 => this.limit, _ => abs(left) };
        show_number(panel.digits, min(number, energy.most));
        let is_over = if index == 1 { 0 } else if this.limit >= 0 && left < 0 { 1 } else { 0 };
        panel.plate.look = is_over;
        if index == 2 {
            panel.label.look = is_over;
        }
    }
}

// The borg of a slot goes under its number, and both go over the slots that follow.
fn ring_order() {
    for index in range(this.ring.slots.len() - 1, -1, -1) {
        let slot = this.ring.slots[index];
        if slot.icon != () {
            this.ring_layer.raise(slot.icon);
        }
        this.ring_layer.raise(slot.plate);
        for digit in slot.digits {
            this.ring_layer.raise(digit.actor);
        }
    }
}

// Goes to another force, by the shortest side.
fn ring_go(screen, force) {
    let settings = screen.values.ring;
    let count = this.forces.len();
    let way = (force - this.force + count) % count;
    let side = if way <= count / 2 { -settings.turn } else { settings.turn };
    if this.old_ring != () {
        this.ring_remove();
    }
    this.old_ring = this.ring;
    this.old_ring.side = -side;
    this.force = force;
    this.ring_first = 0;
    this.ring_last_first = 0;
    this.ring_turning = settings.turn_ticks;
    this.ring_make(screen, side);
    this.box_fill(screen);
}

// Takes the ring that has left away.
fn ring_remove() {
    let ring = this.old_ring;
    this.ring_layer.remove(ring.name);
    for actor in ring.parts + ring.links + ring.digits.map(|digit| digit.actor) {
        this.ring_layer.remove(actor);
    }
    for slot in ring.slots {
        for actor in [slot.base, slot.glow, slot.limit, slot.plate, slot.icon] + slot.digits.map(|digit| digit.actor) {
            if actor != () {
                this.ring_layer.remove(actor);
            }
        }
    }
    for panel in ring.panels {
        for actor in [panel.label, panel.plate] + panel.digits {
            this.front_layer.remove(actor);
        }
    }
    this.old_ring = ();
}

// Moves the rings, and tells where the slots are.
fn ring_draw(screen) {
    let settings = screen.values.ring;
    let energy = screen.values.energy;
    this.ring_tick += 1;
    this.ring_x = approach(this.ring_x, if this.hides_ring { settings.far } else { 0.0 }, settings.speed);
    if this.ring_moving == 0 {
        this.ring_last_first = this.ring_first;
    }
    let x = this.ring_x;
    let left = this.ring_turning.to_float() / settings.turn_ticks;
    if this.old_ring != () {
        if this.ring_turning < settings.turn_end {
            this.ring_remove();
        } else {
            this.old_ring.one_ring_place(settings, x, 1.0 - left, this.ring_steps(settings, true));
            this.old_ring.one_ring_slide(energy, this.view, true);
        }
    }
    let places = this.ring.one_ring_place(settings, x, left, this.ring_steps(settings, false));
    if places != () {
        this.slot_places = places;
    }
    this.ring.one_ring_slide(energy, this.view, this.hides_ring);
    this.ring_shine(settings);
    this.ring_layer.shade([0.0, 0.0, 0.0], if this.is_over_ring { settings.shade } else { 0.0 });
}

// Where each slot is on the ring now: its distance, its angle, and those of the limit before it.
// The ring that leaves stays on the slots it had.
fn ring_steps(settings, is_leaving) {
    let count = this.ring_radii.len();
    let first = if is_leaving { 0 } else { this.ring_first };
    let last = if is_leaving { 0 } else { this.ring_last_first };
    let key = `${first} ${last} ${if first == last { 0 } else { this.ring_moving }}`;
    let known = if is_leaving { this.old_ring.key } else { this.ring.key };
    if known == key {
        return ();
    }
    let share = 1.0 - this.ring_moving.to_float() / settings.step_ticks;
    let steps = [];
    for slot in 0..count {
        let to = (slot - first + count) % count;
        let from = (slot - last + count) % count;
        let step = #{
            radius: between(this.ring_radii[from], this.ring_radii[to], share),
            angle: between(this.ring_angles[from], this.ring_angles[to], share),
        };
        let is_back = (to - from + count) % count > settings.half_turn;
        let before = if is_back { to + 1.0 - share } else { from + share } - 0.5;
        let before = (before + count) % count;
        let whole = before.to_int();
        let next = (whole + 1) % count;
        let part = before - whole;
        step.limit_radius = between(this.ring_radii[whole], this.ring_radii[next], part);
        step.limit_angle = between(this.ring_angles[whole], this.ring_angles[next], part);
        steps.push(step);
    }
    #{ key: key, steps: steps, links: this.ring_link_steps(settings.links, first, last, 1.0 - share) }
}

// Turn and shape of each link, and whether it is shown.
fn ring_link_steps(settings, first, last, left) {
    let count = this.ring_radii.len();
    let links = [];
    for link in 0..settings.count {
        let to = (first + link + settings.first + count) % count;
        let from = (last + link + settings.first + count) % count;
        let row = this.ring_links[link];
        let turn = row.angle;
        let shape = row.shape;
        if to != from {
            let share = left;
            if (to - from + count) % count > count / 2 {
                share = 1.0 - share;
                to = from;
            }
            turn = between(turn, this.ring_links[link + 1].angle, share);
            shape = between(shape, this.ring_links[link + 1].shape, share);
        }
        links.push(#{ turn: turn, shape: shape, slot: to });
    }
    links
}

// A number between two others.
fn between(from, to, share) {
    from + (to - from) * share
}

// Degrees of an angle of the disc, which has 65536 units in a turn.
fn disc_degrees(angle) {
    angle * 360.0 / 65536.0
}

// Places a ring that is some of the way outside, and tells where its slots are when it has moved.
fn one_ring_place(settings, x, share, steps) {
    if steps != () {
        this.steps = steps.steps;
        this.link_steps = steps.links;
        this.key = steps.key;
    }
    let turn = this.side * share;
    let placed = `${x} ${turn} ${this.key}`;
    if this.placed == placed {
        return;
    }
    this.placed = placed;
    let spin = turn.to_radians();
    let sine = sin(spin);
    let cosine = cos(spin);
    let middle = [settings.place[0] + x, settings.place[1], settings.place[2]];
    for part in this.parts {
        part.x = middle[0];
        part.turn_y = turn;
    }
    for digit in this.digits {
        let place = digit.place;
        let along = place[0] + digit.alone;
        digit.actor.place(middle[0] + cosine * along + sine * place[2], middle[1] + place[1], middle[2] - sine * along + cosine * place[2]);
        digit.actor.turn_y = turn;
    }
    this.name.follow(this.parts[0]);
    let places = [];
    let last = this.slots.len() - 1;
    for (step, index) in this.steps {
        let angle = disc_degrees(step.angle).to_radians();
        let along = settings.centre + step.radius + settings.arm * cos(angle);
        let across = -settings.arm * sin(angle);
        let place_x = middle[0] + cosine * along + sine * across;
        let place_z = middle[2] - sine * along + cosine * across;
        places.push([place_x, place_z]);
        this.slots[index].slot_place(settings.slot, place_x, middle[1], place_z);
        let limit = this.slots[index].limit;
        let along = settings.centre + step.limit_radius;
        limit.place(middle[0] + cosine * along, middle[1] + settings.slot.limit.height, middle[2] - sine * along);
        limit.turn_y = turn + disc_degrees(step.limit_angle);
    }
    for (link, index) in this.links {
        let step = this.link_steps[index];
        let place = settings.links.place;
        link.place(middle[0] + cosine * place[0], middle[1] + place[1], middle[2] - sine * place[0]);
        link.turn_y = turn + disc_degrees(step.turn);
        link.shape = step.shape;
    }
    #{ slots: places, middle: [middle[0] + cosine * settings.centre, middle[2] - sine * settings.centre] }
}

// Places the parts of a slot, which `this` is.
fn slot_place(settings, x, y, z) {
    for (actor, place) in [this.base, this.glow, this.plate] {
        let part = switch place { 0 => settings.base, 1 => settings.glow, _ => settings.plate }.place;
        actor.place(x + part[0], y + part[1], z + part[2]);
    }
    for digit in this.digits {
        digit.actor.place(x + digit.place[0] + digit.alone, y + digit.place[1], z + digit.place[2]);
    }
    if this.icon != () {
        let part = settings.icon.place;
        this.icon.place(x + part[0], y + part[1], z + part[2]);
    }
}

// Brings the energy of a ring in front of the camera, or takes it away.
fn one_ring_slide(energy, view, is_away) {
    let shift = approach(this.shift, if is_away { energy.far } else { 0.0 }, energy.speed);
    if shift == this.shift && "is_slid" in this {
        return;
    }
    this.shift = shift;
    this.is_slid = true;
    for panel in this.panels {
        let place = [panel.place[0] + shift, panel.place[1], panel.place[2]];
        for (actor, part) in [panel.label, panel.plate] + panel.digits {
            view.place_before(actor, place, panel.places[part]);
        }
    }
}

// Lights the slot under the hand, the links and the limit.
fn ring_shine(settings) {
    let parts = settings.slot;
    let glow = parts.glow.step * this.ring_tick % parts.glow.count;
    this.ring.parts[0].look = this.ring_tick % settings.light_count;
    for (slot, index) in this.ring.slots {
        let is_lit = this.slot == index;
        slot.base.look = if is_lit { parts.lit } else { 0.0 };
        slot.glow.visible = is_lit;
        slot.limit.visible = this.first_out >= 0 && (index == 0 || index == this.first_out);
        if is_lit {
            slot.glow.look = glow;
        }
    }
    let pulse = sin((settings.links.pulse * this.ring_tick).to_radians()) / 2.0 + 0.5;
    for (link, index) in this.ring.links {
        link.look = pulse;
        link.visible = this.ring.link_steps[index].slot < this.first_out;
    }
}
