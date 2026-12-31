// The borgs of a force in a quarter of the versus, one under the other.
// In these functions, `this` is the panel of the quarter, or one of the rows where it is told.

// Makes the rows, `row` being the number of the borg that would be in the middle.
fn members_open(row) {
    let settings = this.settings.members;
    let quarter = this.quarter;
    for index in 0..settings.rows {
        let height = settings.apart * (settings.middle - index);
        let parts = new_parts(quarter.layer, quarter.scene, [0.0, height, settings.depth]);
        parts.parts_put(settings.plate, [0.0, 0.0, 0.0]);
        parts.light = parts.parts_put(settings.light.piece, settings.light.place);
        this.rows.push(#{
            parts: parts,
            height: height,
            // Its place from the middle, the number of its borg and the one it shows.
            shift: index - settings.middle,
            member: row + index - settings.middle,
            shown: (),
        });
    }
}

fn members_draw(screen, choice) {
    if this.rows.is_empty() {
        return;
    }
    let settings = this.settings.members;
    let count = if this.force == () { 0 } else { this.force.units.len() };
    let is_gone = !choice.there.members;
    let steps = settings.steps;
    let step = settings.apart / if choice.active.members { steps.active } else { steps.opening };
    for index in 0..this.rows.len() {
        this.rows[index].row_move(settings, choice.row, step);
        let member = this.rows[index].member;
        is_gone = is_gone && member >= count;
        let unit = if member >= 0 && member < count { this.force.units[member] };
        this.rows[index].parts.parts_show(unit != ());
        if unit == () {
            continue;
        }
        if this.rows[index].shown != member {
            this.rows[index].shown = member;
            this.rows[index].row_shows(screen, settings, unit, this.quarter);
        }
        let light = this.rows[index].parts.light;
        light.look = choice.file;
        light.turn_z += settings.light.turn;
    }
    if is_gone {
        for index in 0..this.rows.len() {
            this.rows[index].parts.parts_cut(0);
        }
        this.rows = [];
    }
}

// Goes to its place, then takes the next borg when it is halfway to the next place. `this` is a row.
fn row_move(settings, row, step) {
    let target = this.height;
    let wanted = row + this.shift;
    let place = this.parts.place;
    if this.member != wanted {
        let far = place[1] - this.height;
        let apart = settings.apart;
        if far.abs() >= apart / 2.0 {
            place[1] += if far > 0.0 { -apart } else { apart };
            this.member = wanted;
        } else {
            target += if wanted < this.member { -apart } else { apart };
        }
    }
    place[1] = step_to(place[1], target, step);
    this.parts.parts_move(place);
}

// Shows a borg, its level and its energy. `this` is a row.
fn row_shows(screen, settings, unit, quarter) {
    this.parts.parts_cut(2);
    let borg = screen.definitions("borgs")[unit.borg];
    let colour = this.parts.parts_put(settings.colour.piece, settings.colour.place);
    colour.look = screen.definitions("tables").stock.colours.index_of(unit.colour);
    if borg.contains("icon") {
        let icon = this.parts.parts_add(quarter.layer.picture(borg.icon), settings.icon.place);
        icon.width = settings.icon.size;
        icon.height = settings.icon.size;
    }
    let words = settings.name;
    let name = this.parts.parts_add(quarter.layer.write(quarter.texts, screen.translate(borg.name)), words.place);
    name.stance = "upright";
    name.size = words.size;
    name.advance = words.advance;
    name.colour = words.colour;
    this.row_writes(settings, unit.level + 1, settings.level);
    this.row_writes(settings, unit.cost, settings.cost);
}

// Writes a number from its first digit. `this` is a row.
fn row_writes(settings, number, place) {
    let digit = settings.digit;
    for (look, index) in figures(number, settings.most) {
        let actor = this.parts.parts_put(digit.piece, sum_places(place, [digit.step * index, 0.0, 0.0]));
        actor.width = digit.size;
        actor.height = digit.size;
        actor.look = look;
    }
}
