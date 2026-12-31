// The menus of the online games on the whole window: what the page has, the line the player is on, and what the mouse does.
// In the functions that change it, `this` is the board.

fn new_online_board(screen) {
    let tables = screen.definitions("tables");
    let look = tables.window_look + tables.online_look;
    look.texts = tables.online.words;
    look.colours += look.tints;
    look.header.emblem = look.emblem;
    let board = new_window_board(screen, look);
    // What the page is made of: `menu`, `list`, `form`, `lobby`, `choices`, `person`, `facing` or `forces`.
    board.kind = "menu";
    // What is written over the lines, what is shown besides them, and what is told under them.
    board.heading = "";
    board.facts = #{};
    board.told = [];
    // The line whose choice the player has just changed.
    board.changed = ();
    // What shows where the letters go, and ticks since it was drawn.
    board.caret = ();
    board.beat = 0;
    board
}

fn board_open(screen) {
    this.pointer = screen.pointer;
    this.held = ();
}

// Reads the keys of the computer, whose names are beside what they do.
fn board_learn(screen) {
    let computer = screen.computer;
    if computer != this.computer {
        this.computer = computer;
        this.is_stale = true;
    }
}

// Whether the player can choose something.
fn board_is_ready() {
    this.opened >= this.look.opening
}

// Goes to another page, whose name is over the others when it is one of them.
fn board_goes_to(pages, page, kind) {
    if this.page != page || this.kind != kind {
        let place = pages.index_of(page);
        let before = this.pages.index_of(this.page);
        this.side = if place == before { 0 } else if place > before { 1 } else { -1 };
        this.turned = if this.side == 0 { this.look.turning } else { 0 };
        this.first = 0;
        this.bar_height = ();
    }
    this.pages = pages;
    this.page = page;
    this.kind = kind;
    this.is_stale = true;
}

fn board_titles(title, heading) {
    this.words.title = title;
    this.heading = heading;
}

// Gives the page its lines, the chosen one being the one with an identifier, or else the first one that is open.
fn board_lists(lines, chosen) {
    let place = if chosen == () { -1 } else { lines.index_of(|line| line.id == chosen) };
    if place < 0 || !lines[place].is_open {
        place = lines.index_of(|line| line.is_open && !("group" in line));
    }
    // The mouse does nothing of what was drawn for other lines.
    if this.lines.map(|line| line.id) != lines.map(|line| line.id) {
        this.zones = [];
        this.held = ();
    }
    this.lines = lines;
    this.line = max(place, 0);
    this.is_stale = true;
}

fn board_choice() {
    if this.line < this.lines.len() && this.lines[this.line].is_open {
        this.lines[this.line].id
    }
}

// Goes to another line of the same group, and tells whether there is one.
fn board_goes(step) {
    let count = this.lines.len();
    if count == 0 {
        return false;
    }
    let group = this.lines[this.line].get("group");
    let next = this.line;
    for tried in 0..count {
        next = (next + step + count) % count;
        if this.lines[next].is_open && this.lines[next].get("group") == group {
            break;
        }
    }
    let is_other = next != this.line;
    this.board_chooses(next);
    is_other
}

// Goes to a line of another group, or to the one the player was on, and tells whether there is one.
fn board_crosses(group, chosen) {
    let place = -1;
    for (line, index) in this.lines {
        if line.is_open && line.get("group") == group && (place < 0 || line.id == chosen) {
            place = index;
        }
    }
    if place < 0 || place == this.line {
        return false;
    }
    this.board_chooses(place);
    true
}

fn board_chooses(line) {
    if line != this.line {
        this.line = line;
        this.is_stale = true;
    }
}

// Tells some lines under the page.
fn board_tells(lines) {
    if lines != this.told {
        this.told = lines;
        this.is_stale = true;
    }
}

fn board_draw(screen) {
    let half = this.board_half();
    this.board_clear();
    this.caret = ();
    this.look.hints = this.look.kind_hints[this.kind];
    if !this.pages.is_empty() {
        this.look.hints = this.look.kind_hints.turning + this.look.hints;
    }
    this.frame_back(half);
    let top = this.frame_head(half);
    let bottom = this.told_draw(this.frame_foot(half), half[0] * 2.0);
    switch this.kind {
        "lobby" => this.lobby_draw(half, top, bottom),
        "choices" => this.choices_draw(top, bottom),
        "person" => this.person_draw(top, bottom),
        "facing" => this.facing_draw(half, top, bottom),
        "forces" => this.forces_draw(half, top, bottom),
        "list" | "form" => this.list_draw(top, bottom),
        _ => this.menu_draw(top, bottom),
    }
}

// Shows where the letters go, now and then.
fn board_beats() {
    this.beat += 1;
    if this.caret != () {
        this.caret.visible = this.beat % this.look.caret.ticks < this.look.caret.shown;
    }
}

// Goes to what is under the mouse.
fn mouse_reach(screen, sounds, zone) {
    let place = if zone.act == "choice" { zone.place[0] } else { zone.place };
    if zone.act in ["line", "button", "choice"] && place != this.line && this.lines[place].is_open {
        this.board_chooses(place);
        screen.sound(sounds.move);
    }
}

// Does what is under the mouse on the page, and gives the zone when it is for the screen.
fn mouse_press(screen, values, zone, at) {
    switch zone.act {
        "choice" => this.rows_choose(screen, values, this.lines[zone.place[0]], zone.place[1]),
        "rail" => {
            this.held = zone;
            this.mouse_drag(screen, values, at);
        }
        "line" => (),
        _ => return zone,
    }
    ()
}

fn mouse_drag(screen, values, at) {
    this.mouse_rail(at);
}

// A choice of a line is only told to the screen, which knows what it changes.
fn page_choose(screen, values, line, at) {
    this.changed = #{ id: line.id, at: at };
    true
}

fn page_press(screen, values, line) {
    #{ act: "button", place: this.line }
}
