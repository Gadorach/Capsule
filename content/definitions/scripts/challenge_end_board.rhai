// What a player has done in a course of the challenge: the time, the points, and the borgs that are defeated.
// In the functions that change it, `this` is the board. The view goes up and down in front of it, but not in front of
// the button and of the arrows, which have a layer of their own.

fn new_end_board(screen, layers, scene, view, player, ticks) {
    let values = screen.values;
    let tables = screen.definitions("tables");
    let board = #{
        // What is on the board stays at the top of a high picture.
        layer: layers[0].held([0.0, 1.0]),
        sight: values.sight,
        scene: scene,
        view: view,
        port: player.port,
        step: "coming",
        tick: 0,
        height: view.height,
        field_of_view: values.field_of_view,
        plates: [],
        // How far below its place a plate comes from in a picture of the original shape.
        below: values.plates.below * view.size[1],
    };
    for row in tables.challenge_end_plates.rows {
        board.end_plate(row, values.plates);
    }
    board.end_time(tables, min(ticks / values.ticks_by_second, values.last_second), values.plates);
    board.end_number(tables, 1, tables.challenge_end_numbers.rows.len() - 1, player.points, false, values.plates);
    board.borgs = new_end_borgs(screen, board, player.defeated);
    let settings = #{
        scene: scene,
        stretch: view.stretch,
        prompt: #{ place: view.button, size: view.size, beat: values.arrows.beat, pieces: [] },
        arrows: values.arrows + #{ size: view.size },
    };
    for (row, position) in tables.challenge_end_button.rows {
        let place = tables.challenge_end_button_places.rows[position].place;
        settings.prompt.pieces.push(#{ piece: row.piece, place: place });
    }
    board.button = new_results_prompt(settings, layers[1].held(values.button_hold));
    board.arrows = new_results_arrows(settings, layers[1]);
    board.end_prompt(false);
    board.end_look();
    board
}

// How much more of the board than the original a high picture shows.
fn end_room() {
    this.sight * (this.layer.spread[1] - 1.0)
}

// Adds a piece to parts of the board, which `this` is, at a place that is stretched as their view is.
fn end_put(view, piece, place) {
    let actor = this.parts_put(piece, [place[0] * view.stretch, place[1] * view.size[1], place[2]]);
    actor.width = view.size[0] * view.stretch;
    actor.height = view.size[1];
    actor
}

// Adds a plate, which is hidden until it comes.
fn end_plate(row, settings) {
    let plate = new_parts(this.layer.opened(settings.seam), this.scene, [0.0, -this.below - this.end_room(), 0.0]);
    plate.delay = max(row.delay, 1);
    plate.stand = row.place;
    plate.end_put(this.view, row.piece, row.place);
    // Its numbers go with the right side of a wide picture.
    plate.layer = this.layer.held([1.0, 1.0]);
    plate.parts_show(false);
    this.plates.push(plate);
}

// Writes the hours, the minutes and the seconds on the first plate, but those that are 0: the first ones, or all of them.
fn end_time(tables, seconds, settings) {
    let numbers = [seconds / 3600, seconds / 60 % 60, seconds % 60];
    let is_after = false;
    for (number, row) in numbers {
        if number > 0 || settings.shows_zeros && is_after {
            this.end_number(tables, 0, row, number, is_after, settings);
            is_after = true;
        }
    }
}

// Writes a number and its unit on a plate, with all its digits when it is after another one.
fn end_number(tables, plate, row, number, is_after, settings) {
    let kind = tables.challenge_end_numbers.rows[row];
    let columns = tables.challenge_end_columns.rows[row].places;
    let looks = if number < 0 { figures(-number, -settings.least) } else { figures(number, settings.most) };
    if is_after {
        while looks.len() < kind.digits {
            looks.insert(0, 0);
        }
    }
    let first = kind.digits - looks.len();
    for (look, position) in looks {
        let digit = this.end_plate_put(plate, settings.digit, columns[first + position]);
        digit.look = look;
    }
    if number < 0 {
        this.end_plate_put(plate, settings.minus, columns[first - 1]);
    }
    this.end_plate_put(plate, kind.unit, columns[kind.digits]);
}

// Adds a piece to a plate, on its line.
fn end_plate_put(position, piece, x) {
    let stand = this.plates[position].stand;
    let actor = this.plates[position].end_put(this.view, piece, [stand[0] + x, stand[1], stand[2]]);
    actor.visible = false;
    actor
}

fn board_move(port, values) {
    let view = this.view;
    this.tick += 1;
    switch this.step {
        "coming" => if this.plates_come(values.plates) {
            this.step = "counting";
        },
        "counting" => if this.borgs.borgs_come(values.borgs) {
            this.step = "reading";
            this.tick = 0;
        },
        "reading" => {
            let way = if port.held("up") { -1 } else if port.held("down") { 1 } else { 0 };
            let bottom = this.board_bottom(values.borgs);
            this.height = max(min(this.height + view.step * way, bottom), view.height);
            this.end_look();
            if port.pressed("confirm") || port.pressed("start") {
                this.step = "leaving";
            }
            this.end_prompt(this.step == "reading");
        }
        "leaving" => {
            this.height += view.leaving;
            this.end_look();
        }
    }
}

// Moves the plates, and tells whether they are all there.
fn plates_come(settings) {
    let are_there = true;
    for position in 0..this.plates.len() {
        let after = this.tick - this.plates[position].delay;
        if after < 0 || after > settings.ticks {
            are_there = are_there && after > settings.ticks;
            continue;
        }
        are_there = are_there && after == settings.ticks;
        let share = 1.0 - after.to_float() / settings.ticks;
        this.plates[position].parts_show(true);
        this.plates[position].parts_move([0.0, -(this.below + this.end_room()) * share, 0.0]);
    }
    are_there
}

// The highest the board goes.
fn board_bottom(settings) {
    let bottom = this.view.bottom;
    let last = this.borgs.last_row(settings);
    if last < bottom.from { this.view.height } else { max(bottom.first + bottom.step * last - this.end_room(), this.view.height) }
}

fn end_prompt(is_shown) {
    let height = this.height;
    let bottom = this.board_bottom(this.borgs.settings);
    this.button.prompt_update(is_shown);
    this.arrows.arrows_update(is_shown, [height > this.view.height, height < bottom]);
}

// Looks at the board from its height.
fn end_look() {
    this.layer.look([0.0, -this.height, 0.0], [0.0, -this.height, -1.0], this.field_of_view);
}
