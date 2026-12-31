// A line of a list of the garage.
// In the functions that change it, `this` is the line.

// Makes a line from its height. `page` is its position in the pictures.
fn new_line(layer, settings, height, page) {
    let line = settings.line;
    let names = layer.held(line.holds.names);
    let others = layer.held(line.holds.others);
    let made = #{ height: height, page: page };
    made.plate = line_part(layer.held(line.holds.plate), line.plate, height);
    made.button = line_part(names, line.button, height);
    made.fresh = line_part(names, line.fresh, height);
    made.colour = line_part(names, #{ piece: line.colour.pieces.gold, place: line.colour.place }, height);
    made.rarity = line_part(others, #{ piece: line.rarity.pieces[0], place: line.rarity.place }, height);
    made.kind = line_part(others, line.kind, height);
    made.plate.look = page;
    made.numbers = [];
    for (column, index) in [line.number, line.energy, line.level] {
        let around = if index == 0 { names } else { others };
        let digits = [];
        for index in 0..column.digits {
            digits.push(line_part(around, #{ piece: line.digit.piece, place: column.place }, height));
        }
        made.numbers.push(digits);
    }
    made.name = list_text(names, line.name, [line.name.place[0], line.name.place[1] + height, line.name.place[2]]);
    made.name.colour = line.name_colours[page];
    made
}

fn line_part(layer, part, height) {
    put_straight(layer, "deck", part.piece, [part.place[0], part.place[1] + height, part.place[2]])
}

// A text among the pieces.
fn list_text(layer, look, place) {
    let text = layer.write("messages", "");
    text.stance = "upright";
    text.x = place[0];
    text.y = place[1];
    text.z = place[2];
    text.size = look.size;
    text.advance = look.advance;
    if "colour" in look {
        text.colour = look.colour;
    }
    text
}

// Shows nothing but the plate.
fn line_clear() {
    for actor in [this.button, this.fresh, this.colour, this.rarity, this.kind] {
        actor.visible = false;
    }
    for digits in this.numbers {
        for digit in digits {
            digit.visible = false;
        }
    }
    this.name.visible = false;
}

// Shows a thing: its number in the list, its name, what the columns tell, and whether it is chosen.
fn line_show(settings, shown) {
    let line = settings.line;
    let look = if shown.is_chosen { settings.chosen_look } else { this.page };
    let size = if shown.is_chosen { settings.chosen_size } else { 1.0 };
    let depth = if shown.is_chosen { settings.chosen_depth } else { 0.0 };
    this.button.visible = true;
    this.button.look = look;
    this.fresh.visible = shown.is_new;
    this.colour.visible = shown.colour in line.colour.pieces;
    if this.colour.visible {
        this.colour.piece = line.colour.pieces[shown.colour];
    }
    this.colour.x = if shown.is_crystal { line.colour.crystals_x } else { line.colour.place[0] };
    this.rarity.visible = shown.info != "kind";
    this.rarity.piece = line.rarity.pieces[shown.rarity];
    this.rarity.x = if shown.is_crystal { line.rarity.crystals_x } else { line.rarity.place[0] };
    this.kind.visible = shown.info == "kind";
    this.kind.piece = line.kind.piece + shown.kind;
    this.kind.look = look;
    for part in ["button", "fresh", "colour", "rarity", "kind"] {
        this[part].size = size;
        this[part].z = line[part].place[2] + depth;
    }
    let is_told = shown.info == "energy";
    this.line_number(line.digit, line.number, 0, padded(shown.number, line.number.digits, "0"), size, depth);
    this.line_number(line.digit, line.energy, 1, if is_told { padded(shown.energy, line.energy.digits, " ") } else { "" }, size, depth);
    this.line_number(line.digit, line.level, 2, if is_told && shown.level >= 0 { shown.level.to_string() } else { "" }, size, depth);
    this.name.visible = true;
    this.name.write(shown.name);
    this.name.size = line.name.size * size;
    this.name.advance = line.name.advance * size;
    this.name.z = line.name.place[2] + depth;
    this.name.colour = if shown.is_in_force {
        line.force_colour
    } else if shown.is_chosen {
        line.chosen_colour
    } else {
        line.name_colours[this.page]
    };
}

// Shows the figures of a column. Those shorter than their column are centred.
fn line_number(digit, column, position, written, size, depth) {
    let shift = (column.digits - written.len()) * digit.step / 2.0;
    for (actor, index) in this.numbers[position] {
        let figure = if index < written.len() { written.sub_string(index, 1) } else { " " };
        actor.visible = figure != " ";
        if actor.visible {
            actor.look = parse_int(figure) + digit.looks * this.page;
            actor.x = column.place[0] + digit.step * index + shift;
            actor.z = column.place[2] + depth;
            actor.size = size;
        }
    }
}
