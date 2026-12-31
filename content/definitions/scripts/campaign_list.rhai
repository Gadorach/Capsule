// Missions of a place, and the title of the chosen one.
// In the functions that change it, `this` is the list.

fn new_campaign_list(settings, layer) {
    let list = #{
        settings: settings,
        layer: layer,
        // Outside, `arriving`, `there`, `leaving`, `chosen`, `rising`, `titled` or `returning`.
        state: "away",
        tick: 0,
        count: 0,
        place: 0,
        missions: [],
        titles: [],
        stars: [],
        first: 0,
        cursor: 0,
        lines: [],
        // The titles that no picture gives, one for each line.
        written: [],
        arrows: [],
        alarms: [],
    };
    for arrow in settings.arrows {
        let actor = put(layer, settings.scene, arrow.piece, arrow.place);
        actor.turn_z = arrow.turn;
        actor.visible = false;
        list.arrows.push(actor);
    }
    for alarm in settings.alarms {
        let actor = put(layer.held(settings.alarm_hold), settings.scene, alarm.piece, alarm.place);
        actor.turn_z = alarm.turn;
        actor.visible = false;
        list.alarms.push(actor);
    }
    list
}

// Fills the list with the missions of a place.
fn list_fill(board, place) {
    this.missions = board.missions;
    this.titles = board.titles;
    this.stars = board.stars;
    this.place = place;
    this.first = 0;
    this.cursor = 0;
}

// Goes to a mission of the list.
fn list_choose(mission) {
    let position = max(this.missions.index_of(mission), 0);
    let rows = this.settings.rows;
    this.first = min(position, max(this.missions.len() - rows, 0));
    this.cursor = position - this.first;
}

fn list_mission() {
    this.missions[this.first + this.cursor]
}

fn list_open() {
    this.list_draw();
    this.state = "arriving";
    this.tick = 0;
}

// Shows the title of the chosen mission at once.
fn list_show_title() {
    this.list_draw();
    this.state = "titled";
}

fn list_go(state) {
    this.state = state;
    this.tick = 0;
}

// Name of the scene with the titles of a place.
fn list_scene() {
    let digits = min(this.place, this.settings.last_scene).to_hex();
    `titles_0${digits}`
}

fn list_draw() {
    this.list_clear();
    let settings = this.settings;
    for row in 0..min(settings.rows, this.missions.len()) {
        let parts = [];
        for part in settings.parts {
            parts.push(put(this.layer, settings.scene, part.piece, part.place));
        }
        let title = settings.title;
        parts.push(put(this.layer, this.list_scene(), 0, title.place));
        this.written.push(new_written_name(this.layer, settings.written));
        for part in parts {
            part.opacity = settings.opacity;
        }
        this.lines.push(parts);
    }
}

fn list_clear() {
    for line in this.lines {
        for part in line {
            this.layer.remove(part);
        }
    }
    for row in 0..this.written.len() {
        this.written[row].name_remove();
    }
    this.lines = [];
    this.written = [];
}

// Goes up and down line by line, and left and right page by page. Tells whether the cursor has moved.
fn list_move(screen) {
    let rows = this.settings.rows;
    let count = this.missions.len();
    let first = this.first;
    let cursor = this.cursor;
    let last_first = max(count - rows, 0);
    let last_cursor = min(rows, count) - 1;
    let is_at_start = first + cursor == 0;
    if screen.repeated("down") {
        if first + cursor + 1 >= count {
            first = 0;
            cursor = 0;
        } else if cursor < rows - 1 {
            cursor += 1;
        } else {
            first += 1;
        }
    } else if screen.repeated("up") {
        if is_at_start {
            first = last_first;
            cursor = last_cursor;
        } else if cursor == 0 {
            first -= 1;
        } else {
            cursor -= 1;
        }
    } else if screen.repeated("right") {
        if first + cursor + 1 >= count {
            first = 0;
            cursor = 0;
        } else if first + cursor + rows < count {
            let position = first + cursor + rows;
            first = min(first + rows, last_first);
            cursor = position - first;
        } else {
            first = last_first;
            cursor = last_cursor;
        }
    } else if screen.repeated("left") {
        if is_at_start {
            first = last_first;
            cursor = last_cursor;
        } else if first < rows {
            cursor = max(first + cursor - rows, 0);
            first = 0;
        } else {
            first -= rows;
        }
    }
    if first == this.first && cursor == this.cursor {
        return false;
    }
    this.first = first;
    this.cursor = cursor;
    true
}

fn list_update() {
    let settings = this.settings;
    this.count += 1;
    this.tick += 1;
    // Height added to the lines, share of the way of the chosen one to the title, and share of the way out of the others.
    let rise = 0.0;
    let out = 0.0;
    let ticks = settings.ticks;
    let is_over = this.tick > ticks;
    switch this.state {
        "arriving" => {
            out = 1.0 - eased(this.tick, ticks);
            if is_over { this.list_go("there"); }
        }
        "leaving" => {
            out = eased(this.tick, ticks);
            if is_over {
                this.list_clear();
                this.list_go("away");
            }
        }
        "chosen" => if this.tick >= settings.blink_ticks { this.list_go("rising"); },
        "rising" => {
            rise = eased(this.tick, ticks);
            out = rise;
            if is_over { this.list_go("titled"); }
        }
        "titled" => {
            rise = 1.0;
            out = 1.0;
        }
        "returning" => {
            rise = 1.0 - eased(this.tick, ticks);
            out = rise;
            if is_over { this.list_go("there"); }
        }
    }
    let moves_title = this.state in ["rising", "titled", "returning"];
    let clearance = this.list_clearance();
    for row in 0..this.lines.len() {
        let is_chosen = row == this.cursor;
        for part in 0..this.lines[row].len() {
            let place = if part < settings.parts.len() { settings.parts[part].place } else { settings.title.place };
            let x = place[0];
            let y = place[1] - settings.gap * row;
            let height = 0.0;
            if is_chosen && moves_title {
                let title = settings.titled[part];
                x += (title[0] - x) * rise;
                y += (title[1] - clearance - y) * rise;
                height = rise;
            } else {
                y += settings.far * out;
                height = -out;
            }
            let actor = this.lines[row][part];
            actor.x = x;
            actor.y = y;
            // The title goes with the top of the picture, the others leave by the bottom.
            actor.hold = [0.0, height];
            actor.visible = is_chosen || out < 1.0;
            let is_dark = !is_chosen || this.state == "chosen" && (this.tick / settings.blink) % 2 == 1;
            let shade = if is_dark { settings.shade } else { 1.0 };
            actor.red = shade;
            actor.green = shade;
            actor.blue = shade;
        }
        if this.lines.len() > row {
            this.lines[row][settings.icon].look = if this.stars[this.first + row] > 0 { 1.0 } else { 0.0 };
            this.list_draw_title(row);
        }
    }
    this.list_update_arrows();
    this.list_update_alarms();
}

// The title of a line is a picture of the place, or a name that takes the place of this picture.
fn list_draw_title(row) {
    let title = this.titles[this.first + row];
    let picture = this.lines[row][this.settings.parts.len()];
    if type_of(title) == "string" {
        this.written[row].name_write(title);
        this.written[row].name_replace(picture);
    } else {
        this.written[row].name_write("");
        picture.piece = title;
    }
}

// The arrows tell that there are other missions.
fn list_update_arrows() {
    let settings = this.settings;
    let is_shown = this.state == "there" && this.count % settings.arrow_ticks < settings.arrow_shown;
    this.arrows[0].visible = is_shown && this.first > 0;
    this.arrows[1].visible = is_shown && this.first + settings.rows < this.missions.len();
}

// The alarm blinks next to the title of the hardest missions.
fn list_update_alarms() {
    let settings = this.settings;
    let is_shown = this.state == "titled" && this.stars[this.first + this.cursor] == settings.alarming;
    let clearance = this.list_clearance();
    for alarm in 0..this.alarms.len() {
        this.alarms[alarm].y = settings.alarms[alarm].place[1] - clearance;
        this.alarms[alarm].visible = is_shown;
        this.alarms[alarm].look = 1.0 - (this.count / settings.blink) % 2;
    }
}

// How much lower than in a picture of the original shape the title of the chosen mission is.
fn list_clearance() {
    this.settings.clearance * min(this.layer.spread[1] - 1.0, 1.0)
}
