// The box of the borgs at hand, which goes under the hand.
// In these functions, `this` is the garage.

fn box_open(screen) {
    let settings = screen.values.box;
    this.box_x = settings.place[0];
    this.box_z = settings.place[1];
    this.wall_layer = this.desk_near_layer(screen);
    this.box_layer = this.desk_near_layer(screen);
    this.box_parts = [];
    for (part, index) in settings.parts {
        let layer = if "is_behind" in part { this.wall_layer } else { this.box_layer };
        let around = if index == settings.still_part { layer.fitted("stretched") } else { layer };
        this.box_parts.push(put_straight(around, "deck", part.piece, part.place));
    }
    this.box_covers = [];
    for end in 0..settings.covers.ends.len() {
        this.box_covers.push(box_new_cover(this.wall_layer, settings.covers, screen.values.background));
    }
    // Everything in the box stays where it is, and the camera of its layer goes the other way.
    this.cells_layer = this.desk_near_layer(screen);
    this.icons = [];
    this.icons.pad(this.cells.len(), ());
    this.fresh = [];
    this.tags = [];
    for slot in 0..stock_limits(screen).slots {
        this.tags.push(this.box_new_tag(settings.tag, slot + 1));
    }
    this.cell_cursor = put_straight(this.cells_layer, "deck", settings.cursor.piece, [0.0, 0.0, 0.0]);
    this.box_tick = 0;
    this.box_fill(screen);
}

// What the wall would hide if it went on beyond one of its ends, flat on the desk.
fn box_new_cover(layer, settings, colour) {
    let cover = layer.plain();
    cover.turn_x = -90.0;
    cover.y = settings.height;
    cover.width = settings.width;
    cover.height = settings.depth;
    cover.paint(colour[0], colour[1], colour[2]);
    cover
}

// The number of a slot of the force, that shows over the cell of its borg.
fn box_new_tag(settings, number) {
    let plate = put_straight(this.cells_layer, "deck", settings.piece, [0.0, 0.0, 0.0]);
    let tag = #{ plate: plate, digits: [] };
    let written = number.to_string();
    for (letter, place) in written.to_chars() {
        let digit = put_straight(this.cells_layer, "deck", settings.digit, [0.0, 0.0, 0.0]);
        digit.look = parse_int(letter.to_string());
        let shift = settings.digits[place] + if written.len() == 1 { settings.alone } else { 0.0 };
        tag.digits.push(#{ actor: digit, shift: shift });
    }
    tag
}

// Place of a cell, from the place of the first one.
fn box_place(settings, cell, first) {
    let in_group = cell % (settings.columns * settings.rows);
    let column = cell / (settings.columns * settings.rows) * settings.columns + in_group % settings.columns;
    [first[0] + settings.cell * column, 0.0, first[1] + settings.cell * (in_group / settings.columns)]
}

// Where a cell comes when they are counted from the top of each column.
fn box_order(settings, cell) {
    let in_group = cell % (settings.columns * settings.rows);
    let column = cell / (settings.columns * settings.rows) * settings.columns + in_group % settings.columns;
    column * settings.rows + in_group / settings.columns
}

// Shows what is in the cells after a change.
fn box_fill(screen) {
    let settings = screen.values.box;
    let borgs = screen.definitions("borgs");
    let slots = this.forces[this.force].slots;
    let shown = [];
    shown.pad(this.cells.len(), ());
    let fresh = [];
    for unit in this.kept.owned {
        shown[unit.place] = unit.borg;
        if unit.is_new && unit.number != this.carried {
            fresh.push(unit.place);
        }
    }
    let icons = [];
    for cell in 0..shown.len() {
        let icon = this.icons[cell];
        if icon != () && icon.borg != shown[cell] {
            this.cells_layer.remove(icon.actor);
            this.icons[cell] = ();
            icon = ();
        }
        if icon == () && shown[cell] != () && "icon" in borgs[shown[cell]] {
            let place = box_place(settings, cell, settings.icon.place);
            let actor = this.cells_layer.picture(borgs[shown[cell]].icon);
            actor.place(place[0], place[1], place[2]);
            actor.size = settings.icon.size;
            actor.leans_to_camera = true;
            actor.is_over_all = true;
            icon = #{ actor: actor, borg: shown[cell] };
            this.icons[cell] = icon;
        }
        if icon != () {
            icons.push(#{ actor: icon.actor, order: box_order(settings, cell) });
            let number = this.cells[cell];
            icon.actor.visible = number != this.carried && !this.garage_is_in_force(number);
        }
    }
    for actor in this.fresh {
        this.cells_layer.remove(actor);
    }
    this.fresh = [];
    for cell in fresh {
        this.fresh.push(put_straight(this.cells_layer, "deck", settings.fresh.piece, box_place(settings, cell, settings.fresh.place)));
    }
    // The borgs go over the light of those that are new, the first column over the next ones and its top over its bottom.
    icons.sort(|one, other| other.order - one.order);
    for icon in icons {
        this.cells_layer.raise(icon.actor);
    }
    for (number, slot) in slots {
        let tag = this.tags[slot];
        let unit = this.garage_unit(number);
        let is_shown = unit != () && unit.place < this.cells.len();
        tag.plate.visible = is_shown;
        for digit in tag.digits {
            digit.actor.visible = is_shown;
        }
        if is_shown {
            let place = box_place(settings, unit.place, settings.tag.place);
            tag.plate.place(place[0], place[1], place[2]);
            for digit in tag.digits {
                digit.actor.place(place[0] + digit.shift, place[1], place[2]);
            }
        }
    }
}

// Follows the hand, and turns the lights.
fn box_draw(screen) {
    let settings = screen.values.box;
    this.box_tick += 1;
    for (part, index) in this.box_parts {
        if index == settings.still_part {
            // It goes with the camera, which would see its end otherwise.
            part.x = settings.parts[index].place[0] + this.sight.eye[0] - this.view.eye[0];
            part.z = settings.parts[index].place[2] + this.sight.eye[2] - this.view.eye[2];
            part.look = settings.light.step * this.box_tick % settings.light.count;
        } else {
            part.x = this.box_x;
            part.z = this.box_z;
        }
    }
    let covers = settings.covers;
    for (cover, end) in this.box_covers {
        // The first one goes on to the left of the wall, and the other one to its right.
        cover.x = this.box_x + covers.ends[end] - if end == 0 { covers.width } else { 0.0 };
        cover.z = this.box_z + covers.far;
    }
    let sight = this.sight;
    let from = [this.box_x, this.box_z];
    this.cells_layer.look(shifted(sight.eye, from), shifted(sight.focus, from), sight.field_of_view);
    for actor in this.fresh {
        actor.look = this.box_tick % settings.fresh.count;
    }
    this.cell_cursor.visible = this.cell >= 0;
    if this.cell >= 0 {
        let place = box_place(settings, this.cell, settings.cursor.place);
        this.cell_cursor.place(place[0], place[1], place[2]);
        this.cell_cursor.look = this.box_tick % settings.cursor.count;
    }
}

// A place seen from something that has moved.
fn shifted(place, by) {
    [place[0] - by[0], place[1], place[2] - by[1]]
}
