// The pages made of lines: their names on the left, and what is chosen on the right.
// The menu tells what its lines do: `page_choose` with a choice, `page_slide` with a share, and `page_press` with a button.
// In these functions, `this` is the board.

fn rows_update(screen, values) {
    let sounds = values.sounds;
    let count = this.lines.len();
    if count == 0 {
        return ();
    }
    let direction = asked_direction(screen);
    if direction == 0 || direction == 1 {
        let step = if direction == 0 { -1 } else { 1 };
        this.rows_go((this.line + step + count) % count);
        screen.sound(sounds.move);
        return ();
    }
    let line = this.lines[this.line];
    if direction != () {
        this.rows_step(screen, values, line, if direction == 2 { -1 } else { 1 }, false);
        return ();
    }
    if !accepts(screen) || line.kind == "slider" {
        return ();
    }
    if line.kind == "choice" {
        this.rows_step(screen, values, line, 1, true);
        return ();
    }
    screen.sound(sounds.accept);
    this.page_press(screen, values, line)
}

// Goes to a line, which is seen from then on.
fn rows_go(line) {
    this.line = line;
    this.first = max(min(this.first, line), line - this.rows + 1);
    this.is_stale = true;
}

// Changes what is chosen on a line, the first choice coming after the last one if it goes round.
fn rows_step(screen, values, line, step, goes_round) {
    let sounds = values.sounds;
    if line.kind == "slider" {
        let share = max(0, min(line.share + step * this.look.volume.step, 100));
        if share != line.share {
            this.page_slide(screen, values, line, share);
            screen.sound(sounds.move);
        }
    } else if line.kind == "choice" {
        let count = line.choices.len();
        let at = line.at + step;
        if goes_round {
            at = (at + count) % count;
        }
        if at >= 0 && at < count {
            this.rows_choose(screen, values, line, at);
        }
    }
}

fn rows_choose(screen, values, line, at) {
    if at != line.at {
        let is_done = this.page_choose(screen, values, line, at);
        screen.sound(if is_done { values.sounds.move } else { values.sounds.refuse });
    }
}

// Draws the lines in the middle of the room between two heights.
fn rows_draw(top, bottom) {
    let panel = this.look.panel;
    let look = this.look.line;
    let count = this.lines.len();
    let room = top - bottom - (panel.margin + panel.inside) * 2.0;
    let step = max(panel.least_step, min(panel.step, room / max(count, 1)));
    this.rows = max(1, min(count, (room / step).floor().to_int()));
    this.first = max(0, min(this.first, count - this.rows));
    let size = [panel.width, this.rows * step + panel.inside * 2.0];
    let middle = [0.0, (top + bottom) / 2.0];
    this.sheets.page.sheet_panel(middle, size);
    if count == 0 {
        this.sheets.page.sheet_words(this.words.none, middle, look.choice, "dim", size[0]);
        return;
    }
    let is_long = count > this.rows;
    let right = size[0] / 2.0 - look.end - if is_long { panel.rail } else { 0.0 };
    let highest = middle[1] + this.rows * step / 2.0 - step / 2.0;
    let chosen = highest - (this.line - this.first) * step;
    if this.lines[this.line].kind != "button" {
        this.rows_bar([size[0] - this.look.bar.margin * 2.0 - if is_long { panel.rail } else { 0.0 }, step - this.look.bar.gap], if is_long { -panel.rail / 2.0 } else { 0.0 }, chosen);
    } else {
        this.bar_height = ();
    }
    for place in this.first..(this.first + this.rows) {
        let height = highest - (place - this.first) * step;
        this.rows_line(this.lines[place], place, height, right, step);
    }
    if is_long {
        this.rows_rail([size[0] / 2.0 - panel.rail, middle[1]], this.rows * step - step / 2.0);
    }
}

// Which of the lines are seen of a list that goes on, over a height around a place.
fn rows_rail(place, whole) {
    let wide = this.look.panel.rail;
    let count = this.lines.len();
    let long = whole * this.rows / count;
    let down = (whole - long) * this.first / (count - this.rows);
    this.sheets.page.sheet_box(place, [wide / 3.0, whole], "well");
    this.sheets.page.sheet_box([place[0], place[1] + (whole - long) / 2.0 - down], [wide / 3.0, long], "edge");
    this.board_zone("rail", 0, place, [wide * 1.5, whole]);
}

// What shows the chosen line, with the screw that turns.
fn rows_bar(size, across, height) {
    let bar = this.look.bar;
    let actors = [this.sheets.page.sheet_box([across, height], size, "bar")];
    let screw = this.sheets.page.sheet_screw([across - size[0] / 2.0 + bar.screw.side - this.look.bar.margin, height], bar.screw.size, "sun");
    for actor in screw.actors {
        actors.push(actor);
    }
    this.board_turns(screw.cross, [0.0, 0.0, bar.screw.turn]);
    this.board_bar(actors, height);
}

fn rows_line(line, place, height, right, step) {
    let look = this.look.line;
    let is_chosen = place == this.line;
    if line.kind == "button" {
        let size = [look.button.width, look.button.height];
        this.sheets.page.sheet_button([0.0, height], size, line.name, is_chosen);
        this.board_zone("button", place, [0.0, height], size);
        return;
    }
    let left = -this.look.panel.width / 2.0;
    let side = left + look.side;
    let most = right - look.room - side - look.note.gap;
    this.board_zone("line", place, [0.0, height], [this.look.panel.width, step]);
    let note = if line.kind == "choice" { line.note } else { "" };
    let beside = if note == "" { 0.0 } else { this.sheets.page.sheet_width(note, look.note) + look.note.gap };
    this.sheets.page.sheet_words(line.name, [side, height], look.word, "light", most - beside);
    let width = min(this.sheets.page.sheet_width(line.name, look.word), most - beside);
    this.sheets.page.sheet_words(note, [side + width + look.note.gap, height], look.note, "dim", most);
    let middle = [right - look.room / 2.0, height];
    if line.kind == "slider" {
        this.rows_slider(line, place, middle);
    } else if line.choices.len() == 2 {
        this.rows_sides(line, place, middle);
    } else {
        this.rows_arrows(line, place, middle);
    }
}

// Two choices beside each other.
fn rows_sides(line, place, middle) {
    let look = this.look.line;
    this.sheets.page.sheet_box(middle, [look.room, look.height], "well");
    let half = look.room / 2.0;
    for (choice, at) in line.choices {
        let side = [middle[0] + (at - 0.5) * half, middle[1]];
        if at == line.at {
            this.sheets.page.sheet_box(side, size_grown([half, look.height], -look.inside), "sun");
        }
        this.sheets.page.sheet_words(choice, side, look.choice, if at == line.at { "ink" } else { "dim" }, half - look.height / 2.0);
        this.board_zone("choice", [place, at], side, [half, look.height]);
    }
}

// One choice among several, with an arrow on each side.
fn rows_arrows(line, place, middle) {
    let look = this.look.line;
    let room = look.room - look.arrow.room * 2.0;
    this.sheets.page.sheet_box(middle, [room, look.height], "sun");
    let choice = line.choices[line.at];
    if type_of(choice) == "map" {
        // A part of a picture stands for the words.
        let shape = choice.area[2].to_float() / choice.area[3];
        let high = min(look.height, room / shape);
        this.sheets.page.sheet_picture(choice.picture, choice.area, middle, [high * shape, high]);
    } else {
        this.sheets.page.sheet_words(choice, middle, look.choice, "ink", room - look.height / 2.0);
    }
    for step in [-1, 1] {
        let side = [middle[0] + step * (look.room - look.arrow.room) / 2.0, middle[1]];
        let at = line.at + step;
        let is_there = at >= 0 && at < line.choices.len();
        let arrow = this.sheets.page.sheet_shape(this.look.shapes.arrow, side, look.arrow.size, if is_there { "sun" } else { "faint" });
        arrow.turn_z = if step < 0 { 180.0 } else { 0.0 };
        if is_there {
            this.board_zone("choice", [place, at], side, [look.arrow.room, look.height]);
        }
    }
}

fn rows_slider(line, place, middle) {
    let look = this.look.line;
    let slider = look.slider;
    let left = middle[0] - look.room / 2.0;
    let long = look.room - slider.room;
    let filled = long * line.share / 100.0;
    this.sheets.page.sheet_box([left + long / 2.0, middle[1]], [long, slider.height], "well");
    if filled > slider.height {
        this.sheets.page.sheet_box([left + filled / 2.0, middle[1]], [filled, slider.height], "sun");
    }
    let knob = this.sheets.page.sheet_screw([left + filled, middle[1]], slider.knob, "sun");
    knob.cross.turn_z = line.share * slider.turn;
    this.sheets.page.sheet_words(`${line.share} %`, [left + long + slider.knob * 1.5, middle[1]], slider, "light", slider.room);
    this.board_zone("slider", [place, left, long], [left + long / 2.0, middle[1]], [long + slider.knob * 2.0, look.height]);
}
