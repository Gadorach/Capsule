// The rows of the results: a label, a number, and the points it gives.
// In the functions that change it, `this` is a row.

fn new_results_rows(settings, layer, sums) {
    let rows = [];
    for position in 0..settings.lines.kinds.len() {
        let line = settings.lines.kinds[position];
        if "is_rare" in line && sums[line.points] == 0 {
            continue;
        }
        let row = #{ order: rows.len(), wait: position * settings.lines.wait, fall: settings.lines.far, pieces: [] };
        row.row_fill(settings, layer, line, sums);
        rows.push(row);
    }
    rows
}

fn row_fill(settings, layer, line, sums) {
    let lines = settings.lines;
    let digits = lines.digits;
    this.row_put(settings, layer, lines.plate.piece, [0.0, 0.0, lines.plate.depth]);
    this.row_put(settings, layer, line.label, [lines.label_x, 0.0, 0.0]);
    if "number" in line {
        this.row_write(settings, layer, digits.numbers, sums[line.number], 1);
    } else if "share" in line {
        let whole = 1;
        for decimal in 0..digits.decimals {
            whole *= 10;
        }
        this.row_write(settings, layer, digits.shares, (sums[line.share] * whole).to_int(), digits.decimals + 1);
        this.row_put(settings, layer, digits.decimal_point.piece, digits.decimal_point.place);
    }
    if "unit" in line && line.unit in lines.units {
        this.row_put(settings, layer, lines.units[line.unit], [digits.unit_x, 0.0, 0.0]);
    }
    if "points" in line {
        this.row_write(settings, layer, digits.points, sums[line.points], 1);
        this.row_put(settings, layer, digits.points_unit.piece, [digits.points_unit.x, 0.0, 0.0]);
    }
}

fn row_put(settings, layer, piece, place) {
    let place = [place[0], place[1], settings.board.depth + place[2]];
    let actor = put_stretched(layer, settings, piece, place, settings.lines.size);
    this.pieces.push(#{ actor: actor, height: place[1] });
    actor
}

// Writes a number at the places of its digits, with `fewest` digits at least.
fn row_write(settings, layer, places, number, fewest) {
    let digits = settings.lines.digits;
    let shown = min(abs(number), digits.largest).to_string();
    while shown.len() < fewest {
        shown = "0" + shown;
    }
    let first = digits.count - shown.len();
    for position in 0..shown.len() {
        let digit = this.row_put(settings, layer, digits.piece, [places[first + position], 0.0, 0.0]);
        digit.look = parse_int(shown.sub_string(position, 1)) + if number < 0 { digits.negative } else { 0 };
    }
    if number < 0 {
        this.row_put(settings, layer, digits.minus.piece, [places[first] + digits.minus.shift, 0.0, 0.0]);
    }
}

// Goes up to the place of the row on the board, and tells whether it is there.
fn row_update(settings, height) {
    if this.wait > 0 {
        this.wait -= 1;
    } else {
        this.fall = max(this.fall - settings.pace, 0.0);
    }
    let height = height + settings.top + settings.step * this.order - this.fall;
    for part in this.pieces {
        part.actor.y = height + part.height;
    }
    this.fall == 0.0
}
