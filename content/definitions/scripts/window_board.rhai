// A menu on the whole window that comes and goes away, with what moves on it and where the mouse does something.
// In these functions, `this` is the board of the menu, which tells how it starts with `board_open` and what it shows with
// `board_draw`.

// What the board of every menu has.
fn new_window_board(screen, look) {
    let words = #{};
    for name in look.texts.keys() {
        words[name] = screen.translate(look.texts[name]);
    }
    let sheets = #{};
    for name in ["back", "page", "head", "foot"] {
        sheets[name] = new_window_sheet(screen, look);
    }
    #{
        look: look,
        words: words,
        // Words on the other side of the name of the screen.
        aside: "",
        sheets: sheets,
        // Names of the pages that are there, and the one that is shown.
        pages: [],
        page: "",
        // The lines of the page, the chosen one, the first one that is seen, and how many are.
        lines: [],
        line: 0,
        first: 0,
        rows: 1,
        // What is known of the computer.
        computer: (),
        // Ticks since the menu has come, up to all of them, and those since the page has, with the side it comes from.
        opened: 0,
        turned: 0,
        side: 0,
        // How wide and high the picture was when everything was drawn.
        spread: (),
        is_stale: true,
        // What fades with the menu, what turns and the ticks it has turned for, and what shows the chosen line.
        behind: [],
        turning: [],
        spun: 0,
        bar: (),
        bar_height: (),
        // Where the mouse does something, where it was, and the place it holds.
        zones: [],
        pointer: (),
        held: (),
    }
}

// Half of the width and of the height of the picture.
fn board_half() {
    [this.look.size[0] / 2.0 * this.spread[0], this.look.size[1] / 2.0 * this.spread[1]]
}

// Takes away what was drawn.
fn board_clear() {
    for name in this.sheets.keys() {
        this.sheets[name].sheet_clear();
    }
    this.zones = [];
    this.turning = [];
    this.bar = ();
}

// Draws the menu, which comes and goes away.
fn board_show(screen, is_there) {
    if is_there && this.opened == 0 {
        this.board_open(screen);
    }
    let step = if is_there { 1 } else { -1 };
    this.opened = max(0, min(this.opened + step, this.look.opening));
    for name in this.sheets.keys() {
        this.sheets[name].layer.visible = this.opened > 0;
    }
    if this.opened == 0 {
        return;
    }
    if this.spread != screen.spread {
        this.spread = screen.spread;
        this.is_stale = true;
    }
    if this.is_stale {
        this.is_stale = false;
        this.board_draw(screen);
    }
    this.board_move();
}

// Keeps an actor turning, which goes on from where the one that was drawn before it was.
fn board_turns(actor, turn) {
    actor.turn_x += turn[0] * this.spun;
    actor.turn_y += turn[1] * this.spun;
    actor.turn_z += turn[2] * this.spun;
    this.turning.push(#{ actor: actor, turn: turn });
}

// Moves what is drawn: the sheets that come, the gears, and what shows the chosen line.
fn board_move() {
    let look = this.look;
    let away = 1.0 - eased(this.opened, look.opening);
    this.turned = min(this.turned + 1, look.turning);
    let aside = 1.0 - eased(this.turned, look.turning);
    this.sheets.head.sheet_slides(0.0, look.header.height * 2.0 * away);
    this.sheets.foot.sheet_slides(0.0, -look.footer.height * 2.0 * away);
    this.sheets.page.sheet_slides(this.side * look.slide * aside, -this.look.size[1] * this.spread[1] * away);
    for actor in this.behind {
        actor.opacity = 1.0 - away;
    }
    this.spun += 1;
    for turning in this.turning {
        let turn = turning.turn;
        turning.actor.turn_x += turn[0];
        turning.actor.turn_y += turn[1];
        turning.actor.turn_z += turn[2];
    }
    if this.bar != () {
        this.bar_height += (this.bar.height - this.bar_height) * look.bar.speed;
        for actor in this.bar.actors {
            actor.y = this.bar_height;
        }
    }
}

// Starts what shows the chosen line where it was before everything was drawn again.
fn board_bar(actors, height) {
    if this.bar_height == () {
        this.bar_height = height;
    }
    this.bar = #{ actors: actors, height: height };
}

// Lets the mouse do something in a box: `act` is what, and `place` the line or the page it is for.
fn board_zone(act, place, middle, size) {
    this.zones.push(#{ act: act, place: place, middle: middle, size: size });
}
