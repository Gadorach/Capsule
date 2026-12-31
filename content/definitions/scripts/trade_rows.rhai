// The rows of a side of the trade.
// In the functions that change it, `this` is a row, but for the first one, where it is the whole screen.

// Writes every row of a side again.
fn rows_show(screen, values, side) {
    let view = this.sides[side];
    let list = view.list;
    let count = switch view.shows {
        "list" => this.entries_of(screen, side, list).len(),
        "offer" => this.picked(side).len(),
        _ => 0,
    };
    this.boards[side].count = count;
    if view.shows != "nothing" {
        let name = this.stocks[side].name;
        this.boards[side].owner.write(if name == () { "" } else { name });
    }
    let rows = this.boards[side].rows.len();
    let shown = if view.shows == "offer" { values.sides.offered_rows } else { rows };
    for index in 0..rows {
        this.boards[side].rows[index].row_clear(list);
        if index < shown && index < count {
            let thing = this.row_thing(screen, side, index);
            let position = view.first[list] + index;
            let is_chosen = view.shows == "list" && position == view.chosen[list];
            this.boards[side].rows[index].row_show(screen, values, view, thing, position, is_chosen);
        }
    }
}

fn new_trade_row(layer, values, pieces, index) {
    let row = #{ index: index, actors: [], listed: [], plates: [], digits: [], levels: [] };
    for piece in pieces {
        let place = [piece.place[0], piece.place[1] + values.rows.gap * index, piece.place[2]];
        let kind = values.kinds.names[piece.kind];
        let actor = put(side_layer(layer, values.fitting, kind, piece.piece, piece.place), "trade", piece.piece, place);
        row.actors.push(actor);
        switch kind {
            "listed" => row.listed.push(actor),
            "plate" => row.plates.push(actor),
            "number" => row.digits.push(actor),
            "level" => row.levels.push(actor),
            _ => row[kind] = actor,
        }
    }
    row
}

// Makes the words of a row, `left` being where its side starts.
fn row_write(screen, words, left) {
    let settings = screen.values.rows.name;
    this.left = left + settings.x;
    for part in ["name", "letter"] {
        let text = words.write("messages", "");
        text.x = this.left;
        text.y = -(settings.y + settings.step * this.index);
        text.size = settings.size;
        text.visible = false;
        this[part] = text;
    }
    this.letter.advance = settings.crystal_advance;
    this.letter.colour = settings.colours.letter;
}

// Shows nothing but what every row has.
fn row_clear(list) {
    for actor in this.listed {
        actor.look = list;
    }
    for actor in this.plates + this.digits + this.levels + [this.colour, this.rarity, this.picked, this.code, this.name, this.letter] {
        actor.visible = false;
    }
}

// Shows a thing, whose position in its list is counted from 0.
fn row_show(screen, values, view, thing, position, is_chosen) {
    let settings = values.rows;
    for plate in this.plates {
        plate.visible = true;
        plate.opacity = 1.0;
        plate.look = if is_chosen {
            settings.plate.chosen
        } else if thing.is_picked {
            settings.plate.picked
        } else {
            view.list
        };
    }
    for (digit, index) in this.digits {
        digit.visible = true;
        digit.look = (position + 1) / settings.number[index] % 10;
    }
    this.picked.visible = thing.is_picked;
    this.colour.visible = thing.colour in settings.colours;
    if this.colour.visible {
        this.colour.piece = settings.colours[thing.colour];
    }
    if view.information == 1 {
        this.rarity.visible = true;
        this.rarity.piece = settings.rarity + screen.definitions("borgs")[thing.borg].rarity[thing.colour];
    } else {
        this.row_show_level(settings.level, thing, if thing.is_picked { 1 } else { view.list });
    }
    this.row_show_name(screen, values, view, thing);
}

// Shows the level of a borg, in the digits of a list. A part has none, and a level below 0 is not shown.
fn row_show_level(settings, thing, look) {
    let level = if thing.kind == "crystals" || thing.level + 1 < 0 { () } else { thing.level + 1 };
    let is_alone = level != () && level < 10;
    for (digit, index) in this.levels {
        digit.visible = index > 0 || !is_alone;
        digit.x = if is_alone { settings.alone } else { settings.places[index] };
        let figure = if level == () {
            settings.none
        } else if index == 0 {
            level / 10 % 10
        } else {
            level % 10
        };
        digit.look = figure + settings.looks * look;
    }
}

// Writes the name of a borg, that of a part with its letter, or the code of a part.
fn row_show_name(screen, values, view, thing) {
    let settings = values.rows.name;
    let is_part = thing.kind == "crystals";
    let has_code = is_part && view.has_codes;
    let name = screen.translate(screen.definitions("borgs")[thing.borg].name);
    this.code.visible = has_code;
    this.name.visible = true;
    this.name.write(if has_code { crystal_code(screen, thing, values.code) } else { name });
    this.name.x = this.left + if has_code { settings.code } else { 0.0 };
    this.name.advance = if is_part && !has_code { settings.crystal_advance } else { settings.advance };
    this.name.colour = if thing.is_held {
        settings.colours.refused
    } else if thing.is_picked {
        settings.colours.picked
    } else {
        settings.colours.lists[min(view.list, settings.colours.lists.len() - 1)]
    };
    this.letter.visible = is_part && !has_code;
    if this.letter.visible {
        this.letter.write(crystal_letter(screen, thing, values.code));
        this.letter.x = this.left + settings.crystal_advance * this.name.width;
    }
}

// Makes the plates of the chosen row beat.
fn row_beat(opacity) {
    for plate in this.plates {
        plate.opacity = opacity;
    }
}
