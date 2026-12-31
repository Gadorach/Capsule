// The page of the keys: what the player holds, then what each of its keys does, in two lists.
// In these functions, `this` is the board, whose `keys` tell where the player is: the row -1 is the one of the devices.

// The lines of a list, with a heading before those of each moment.
fn keys_list(column) {
    let lines = [];
    let device = this.computer.devices[this.keys.device];
    for moment in this.look.keys.columns[column] {
        lines.push(#{ heading: this.words[moment] });
        for control in device.controls {
            if control.moment == moment {
                lines.push(#{ control: control });
            }
        }
    }
    lines
}

fn keys_update(screen, sounds) {
    let direction = asked_direction(screen);
    if direction != () {
        this.keys_go(direction);
        screen.sound(sounds.move);
        return ();
    }
    let keys = this.keys;
    if accepts(screen) {
        if keys.row >= 0 {
            this.keys_press(screen, sounds);
        }
    } else if screen.pressed("extra") {
        let control = this.keys_chosen();
        if control != () && keys.cell < control.keys.len() {
            screen.remove_key(this.computer.devices[keys.device].id, control.id, keys.cell);
            screen.sound(sounds.cancel);
        }
    }
    ()
}

// What the keys of the chosen line do, or nothing on the other places.
fn keys_chosen() {
    let list = this.keys_list(this.keys.column);
    let row = this.keys.row;
    if row < 0 || row >= list.len() { () } else { list[row].get("control") }
}

// Waits for a key on the chosen place, or gives the device its usual ones back.
fn keys_press(screen, sounds) {
    let device = this.computer.devices[this.keys.device].id;
    let control = this.keys_chosen();
    screen.sound(sounds.accept);
    if control == () {
        screen.reset_keys(device);
        return;
    }
    screen.await_key(device, control.id, this.keys.cell);
    this.patience = this.look.keys.patience;
    this.is_stale = true;
}

// Follows a place that waits, until a key has come or the time is over.
fn keys_wait(screen, sounds) {
    this.patience -= 1;
    let has_started = this.patience < this.look.keys.patience - 2;
    if this.patience == 0 {
        screen.keep_keys();
    } else if has_started && (this.computer == () || this.computer.awaited == ()) {
        this.patience = 0;
        screen.sound(sounds.accept);
    }
    if this.patience % this.look.keys.blink == 0 {
        this.is_stale = true;
    }
}

fn keys_go(direction) {
    this.is_stale = true;
    let devices = this.computer.devices.len();
    if direction >= 2 {
        let step = if direction == 2 { -1 } else { 1 };
        if this.keys.row < 0 {
            this.keys.device = (this.keys.device + step + devices) % devices;
            return;
        }
        let control = this.keys_chosen();
        if control == () {
            return;
        }
        let cell = this.keys.cell + step;
        if cell >= 0 && cell <= min(control.keys.len(), this.look.keys.cells - 1) {
            this.keys.cell = cell;
        } else {
            this.keys_cross(step);
        }
        return;
    }
    let count = this.keys_list(this.keys.column).len();
    let step = if direction == 0 { -1 } else { 1 };
    let row = this.keys.row + step;
    // The headings are not chosen, the first one being under the devices.
    if row == 0 {
        row += step;
    }
    if row > count {
        row = -1;
    } else if row < -1 {
        row = count;
    }
    if row > 0 && row < count && !("control" in this.keys_list(this.keys.column)[row]) {
        row += step;
    }
    this.keys.row = row;
    this.keys_settle();
}

// Goes to the other list, on the same row or the nearest one.
fn keys_cross(step) {
    let column = this.keys.column + step;
    if column < 0 || column >= this.look.keys.columns.len() {
        return;
    }
    this.keys.column = column;
    let list = this.keys_list(column);
    this.keys.row = min(this.keys.row, list.len() - 1);
    if !("control" in list[this.keys.row]) {
        this.keys.row -= 1;
    }
    this.keys.cell = if step > 0 { 0 } else { this.look.keys.cells - 1 };
    this.bar_height = ();
    this.keys_settle();
}

// Keeps the chosen place among those the line has.
fn keys_settle() {
    let control = this.keys_chosen();
    this.keys.cell = if control == () { 0 } else { min(this.keys.cell, min(control.keys.len(), this.look.keys.cells - 1)) };
}

fn keys_draw(half, top, bottom) {
    let look = this.look.keys;
    let devices = this.computer.devices;
    this.keys.device = min(this.keys.device, devices.len() - 1);
    this.keys_settle();
    let middle = top - look.margin - look.device.height / 2.0;
    this.keys_devices(half, devices, middle);
    let button = this.look.line.button;
    let low = bottom + look.margin * 2.0 + button.height;
    let high = middle - look.device.height / 2.0 - look.margin;
    let lists = [];
    let most = 0;
    for column in 0..look.columns.len() {
        let list = this.keys_list(column);
        most = max(most, list.len());
        lists.push(list);
    }
    let step = min(look.step, (high - low - look.inside * 2.0) / most);
    let width = min(look.width, (half[0] * 2.0 - look.margin * 2.0 - look.gap) / 2.0);
    let size = [width, most * step + look.inside * 2.0];
    let centre = (high + low) / 2.0;
    for (list, column) in lists {
        let across = (column - 0.5) * (width + look.gap);
        this.sheets.page.sheet_panel([across, centre], size);
        this.keys_lines(list, column, across, centre + most * step / 2.0 - step / 2.0, width, step);
    }
    let is_last = this.keys.row >= lists[this.keys.column].len();
    let place = [0.0, centre - size[1] / 2.0 - look.margin - button.height / 2.0];
    this.sheets.page.sheet_button(place, [button.width, button.height], this.words.reset, is_last);
    this.board_zone("reset", 0, place, [button.width, button.height]);
}

fn keys_devices(half, devices, height) {
    let look = this.look.keys.device;
    let count = devices.len();
    let width = min(look.width, (half[0] * 2.0 - look.room) / count);
    for (device, place) in devices {
        let at = [(place - (count - 1) / 2.0) * width, height];
        let size = [width - look.gap, look.height];
        let is_shown = place == this.keys.device;
        if is_shown && this.keys.row < 0 {
            this.sheets.page.sheet_box(at, size_grown(size, this.look.line.button.outline), "light");
        }
        this.sheets.page.sheet_box(at, size, if is_shown { "bar" } else { "well" });
        this.sheets.page.sheet_words(device.name.to_upper(), at, this.look.line.choice, if is_shown { "light" } else { "dim" }, size[0] - look.height);
        this.board_zone("device", place, at, size);
    }
}

fn keys_lines(list, column, across, highest, width, step) {
    let look = this.look.keys;
    let left = across - width / 2.0;
    let room = width * look.cell.share;
    let wide = (room - look.inside) / look.cells;
    let is_here = column == this.keys.column;
    if is_here && this.keys_chosen() != () {
        let height = highest - this.keys.row * step;
        let bar = this.sheets.page.sheet_box([across, height], [width - look.inside, step], "bar");
        let screw = this.sheets.page.sheet_screw([left + look.screw.side, height], look.screw.size, "sun");
        this.board_turns(screw.cross, [0.0, 0.0, this.look.bar.screw.turn]);
        let actors = [bar];
        for actor in screw.actors {
            actors.push(actor);
        }
        this.board_bar(actors, height);
    }
    for (line, row) in list {
        let height = highest - row * step;
        if "heading" in line {
            this.sheets.page.sheet_words(line.heading, [left + look.heading.side, height], look.heading, look.heading.colour, width);
            continue;
        }
        let keys = line.control.keys;
        let is_chosen = is_here && row == this.keys.row;
        this.sheets.page.sheet_words(line.control.name, [left + look.word.side, height], look.word, "light", width - room - look.word.side - look.cell.gap);
        for cell in 0..look.cells {
            let is_at = is_chosen && cell == this.keys.cell;
            if cell > keys.len() || (cell == keys.len() && !is_chosen) {
                break;
            }
            let at = [left + width - room + (cell + 0.5) * wide, height];
            let size = [wide - look.cell.gap, min(look.cell.height, step - look.cell.gap / 2.0)];
            let is_empty = cell == keys.len();
            let text = if is_empty { "+" } else { keys[cell].to_upper() };
            if is_at && this.patience > 0 {
                text = if (this.patience / look.blink) % 2 == 0 { "?" } else { "" };
            }
            if is_at {
                this.sheets.page.sheet_box(at, size_grown(size, look.cell.outline), "light", look.cell.round + look.cell.outline);
            }
            this.sheets.page.sheet_box(at, size, if is_at { "sun" } else if is_empty { "well" } else { "steel" }, look.cell.round);
            this.sheets.page.sheet_words(text, at, look.cell, if is_empty && !is_at { "dim" } else { "ink" }, size[0] - look.cell.room);
            this.board_zone("key", [column, row, cell], at, [wide, step]);
        }
        this.board_zone("control", [column, row], [across, height], [width, step]);
    }
}
