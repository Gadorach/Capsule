// The screen of the options: its pages, the line the player is on, and what they do there.
// In the functions that change it, `this` is the board.

fn new_option_board(screen) {
    let tables = screen.definitions("tables");
    let board = new_window_board(screen, tables.window_look + tables.option_screen);
    board.page = "sound";
    // Where the player is on the page of the keys, and the ticks that a place still waits for a key.
    board.keys = #{ device: 0, column: 0, row: 1, cell: 0 };
    board.patience = 0;
    // Whether it opens again where the player was.
    board.is_kept = false;
    board.mods = new_content_choice(screen);
    board
}

// Follows the player for a tick, and gives what the main menu has to do: `back`, `credits`, or nothing.
fn board_update(screen, values) {
    this.board_learn(screen);
    if this.patience > 0 {
        this.keys_wait(screen, values.sounds);
        return ();
    }
    if screen.pressed("cancel") {
        return "back";
    }
    for (button, step) in ["previous", (), "next"] {
        if button != () && screen.repeated(button) {
            this.board_turn(this.pages.index_of(this.page) + step - 1);
            screen.sound(values.sounds.move);
            return ();
        }
    }
    let asked = this.mouse_update(screen, values);
    if asked != () {
        return asked;
    }
    if this.page == "keys" {
        this.keys_update(screen, values.sounds)
    } else {
        this.rows_update(screen, values)
    }
}

// Reads what is known of the computer, two of the pages being only there with it.
fn board_learn(screen) {
    let computer = screen.computer;
    if this.pages.len() > 0 && computer == this.computer {
        return;
    }
    this.computer = computer;
    this.pages = this.look.pages;
    if computer == () {
        this.pages = this.look.pages_alone;
    }
    if !this.pages.contains(this.page) {
        this.page = this.pages[0];
    }
    this.is_stale = true;
}

// Goes to another page, those of the ends being next to each other.
fn board_turn(place) {
    let count = this.pages.len();
    let before = this.pages.index_of(this.page);
    this.side = if place > before { 1 } else { -1 };
    this.page = this.pages[(place + count) % count];
    this.turned = 0;
    this.line = 0;
    this.first = 0;
    this.bar_height = ();
    this.keys.column = 0;
    this.keys.row = 1;
    this.keys.cell = 0;
    this.is_stale = true;
}

// Starts on the first page, or where the player was when they come back from the names of those who made the game.
fn board_open(screen) {
    this.board_learn(screen);
    if !this.is_kept {
        this.page = this.pages[0];
        this.board_turn(0);
    }
    this.is_kept = false;
    this.side = 0;
    this.pointer = screen.pointer;
    this.held = ();
}

fn board_draw(screen) {
    let half = this.board_half();
    this.board_clear();
    this.frame_back(half);
    let top = this.frame_head(half);
    let bottom = this.frame_foot(half);
    if this.page == "keys" {
        this.keys_draw(half, top, bottom);
    } else {
        this.lines = this.page_lines(screen);
        this.rows_draw(top, bottom);
    }
}
