// The name a player of the versus writes, and the letters he writes it with.
// In the functions that change it, `this` is the panel.

fn new_name_panel(quarter, settings) {
    let layer = quarter.layer;
    let scene = quarter.scene;
    let plate = settings.plate;
    let bar = settings.bar;
    let panel = #{
        settings: settings,
        quarter: #{ layer: layer, texts: quarter.texts, letter_width: quarter.letter_width },
        // The grid of the picture that is shown, and how many more columns it has on each side.
        grid: (),
        more: (),
        bar: new_parts(layer.held(bar.hold), scene, bar.start),
        plate: new_parts(layer.held(plate.hold), scene, plate.start),
        opacity: 1.0,
        moment: 0.0,
        // The name that is written, and the letters that are shown.
        written: (),
        letters: quarter.letters,
        shown: (),
        rows: [],
        cursor: (),
        chosen: (),
        turn: 0.0,
        darkness: 0.0,
    };
    panel.bar.parts_put(bar.piece, bar.place);
    panel.next = panel.bar.parts_put(bar.next.pieces[0], bar.next.place);
    panel.plate.parts_put(plate.piece, plate.place);
    panel.light = panel.plate.parts_put(plate.light.piece, plate.light.place);
    for part in ["name", "caret"] {
        let words = if part == "caret" { plate.caret.letter } else { "" };
        let text = panel.plate.parts_add(panel.plate.layer.write(quarter.texts, words), plate.name.place);
        text.stance = "upright";
        text.size = plate.name.size;
        text.advance = plate.name.advance;
        text.colour = plate.name.colour;
        panel[part] = text;
    }
    panel.name_fit();
    panel
}

// Lays out the grid, which has as many more columns on both sides as the picture has room for.
fn name_fit() {
    let layer = this.quarter.layer;
    let grid = this.settings.grid;
    let more = ((layer.spread[0] - 1.0) * grid.columns / 2.0).ceiling().to_int();
    if this.more == more {
        return;
    }
    if this.more != () {
        this.remove_letters(layer);
    }
    this.more = more;
    grid.columns += 2 * more;
    grid.before += more;
    grid.corner[0] -= grid.step[0] * more;
    this.grid = grid;
    this.add_letters(this.quarter, grid);
}

fn remove_letters(layer) {
    for row in this.rows {
        for tile in row.tiles {
            layer.remove(tile);
        }
        layer.remove(row.words);
    }
    layer.remove(this.cursor);
    layer.remove(this.chosen);
    this.rows = [];
    this.shown = ();
}

// Adds the grid, whose tiles and letters stay where they are while what they show changes.
fn add_letters(quarter, grid) {
    let layer = quarter.layer;
    let texts = quarter.texts;
    let width = quarter.letter_width;
    for row in 0..grid.rows {
        let y = grid.corner[1] - grid.step[1] * row;
        let tiles = [];
        for column in 0..grid.columns {
            let tile = layer.plain();
            tile.place(grid.corner[0] + grid.step[0] * column, y, grid.corner[2]);
            tile.width = grid.tile[0];
            tile.height = grid.tile[1];
            let colour = grid.colours[row];
            tile.paint(colour[0], colour[1], colour[2]);
            tiles.push(tile);
        }
        let words = grid_text(layer, texts, grid.letters);
        let shift = grid.letters.shift;
        words.advance = grid.step[0] / width;
        words.x = grid.corner[0] + shift[0] + grid.half * words.size * (1.0 - width);
        words.y = y + shift[1];
        words.z = grid.corner[2] + shift[2];
        this.rows.push(#{ tiles: tiles, words: words });
    }
    let cursor = grid.cursor;
    this.cursor = layer.picture(cursor.picture, [0, 0, cursor.size, cursor.size]);
    this.cursor.width = cursor.area[0] / cursor.size;
    this.cursor.height = cursor.area[1] / cursor.size;
    this.chosen = grid_text(layer, texts, #{ size: grid.chosen.size, colour: grid.letters.colour });
}

fn grid_text(layer, texts, look) {
    let words = layer.write(texts, "");
    words.stance = "upright";
    words.size = look.size;
    words.colour = look.colour;
    words
}

fn name_draw(choice, tick, most_letters) {
    this.name_fit();
    let settings = this.settings;
    let is_there = choice.there.name;
    let bar = settings.bar;
    this.next.piece = bar.next.pieces[choice.letters.page];
    this.bar.parts_slide(if is_there { bar.stay } else { this.bar.place_outside(bar.start, bar.stay) }, settings.share);
    let plate = settings.plate;
    let place = if is_there {
        plate.stay
    } else if choice.accepted.name {
        plate.accepted
    } else {
        this.plate.place_outside(plate.start, plate.stay)
    };
    this.plate.parts_slide(place, settings.share);
    this.opacity = step_to(this.opacity, if choice.accepted.name { 0.0 } else { 1.0 }, settings.fading);
    if this.opacity != 0.0 {
        this.moment += plate.light.step;
        if this.moment >= plate.light.count {
            this.moment -= plate.light.count;
        }
        this.light.look = this.moment;
    }
    this.light.opacity = this.opacity;
    this.light.visible = this.opacity > 0.0;
    if this.written != choice.name {
        this.written = choice.name;
        this.name.write(choice.name);
        fit_name(this.name, plate.name, plate.name.room);
    }
    let length = choice.name.len();
    this.caret.x = this.name.x + this.name.advance * this.name.width;
    let is_lit = tick / plate.caret.ticks % 2 == 1;
    this.caret.visible = choice.active.name && length < most_letters && is_lit;
    this.letters_draw(choice.letters, is_there);
}

fn letters_draw(chosen, is_there) {
    let grid = this.grid;
    this.darkness = step_to(this.darkness, if is_there { 1.0 } else { 0.0 }, this.settings.fading);
    this.turn += grid.cursor.turn;
    let is_shown = this.darkness > 0.0;
    if is_shown && this.shown != chosen {
        this.shown = chosen;
        this.letters_show(grid, chosen);
    }
    for row in this.rows {
        row.words.visible = is_shown;
        row.words.opacity = this.darkness;
        for (tile, column) in row.tiles {
            tile.visible = is_shown && row.is_letter[column];
            tile.opacity = this.darkness;
        }
    }
    this.chosen.visible = is_shown;
    this.chosen.opacity = this.darkness;
    this.cursor.visible = is_shown;
    if !is_shown {
        return;
    }
    // The picture turns around its middle before it is stretched, its place being the one of its corner.
    let row = this.rows[chosen.row].words;
    let x = this.middle;
    let area = grid.cursor.area;
    let turn = this.turn.to_radians();
    this.cursor.place(
        x - area[0] / 2.0 * (turn.cos() + turn.sin()),
        row.y + area[1] / 2.0 * (turn.cos() - turn.sin()),
        grid.corner[2] + grid.cursor.depth
    );
    this.cursor.spin_z = this.turn;
}

// Shows the letters around the chosen one, which come back after the last one.
fn letters_show(grid, chosen) {
    let page = this.letters[chosen.page];
    for index in 0..this.rows.len() {
        let letters = page[index];
        let count = letters.len();
        let written = "";
        let is_letter = [];
        for column in 0..grid.columns {
            let letter = letters.sub_string((chosen.column - grid.before + column + count) % count, 1);
            is_letter.push(letter != grid.filler);
            written += if letter == grid.filler { " " } else { letter };
        }
        this.rows[index].words.write(written);
        this.rows[index].is_letter = is_letter;
    }
    let row = this.rows[chosen.row].words;
    this.middle = grid.corner[0] + grid.step[0] * grid.before + grid.letters.shift[0];
    this.chosen.write(page[chosen.row].sub_string(chosen.column, 1));
    this.chosen.x = this.middle + grid.half * this.chosen.size * (1.0 - this.chosen.width);
    this.chosen.y = row.y;
    this.chosen.z = grid.corner[2] + grid.chosen.depth;
}
