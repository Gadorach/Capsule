// Two players trade: each of them opens a save, chooses what to offer, then both agree or not.
// `this` holds both sides, what each player owns, and the picture.

fn start(screen) {
    let values = screen.values;
    this.ports = [];
    for port in 0..screen.ports {
        this.ports.push(screen.port(port));
    }
    // The controller that has opened the menu has the first side. The other one is for whoever comes.
    let port = if "port" in screen.arguments { screen.arguments.port } else { 0 };
    this.sides = [new_trade_side(port), new_trade_side(())];
    // What each player owns, and the order of its three lists.
    this.stocks = [(), ()];
    this.entries = [[(), (), ()], [(), (), ()]];
    // Ticks both players have been asked for their answer.
    this.asking = 0;
    // What the exchange completes, for one side after the other.
    this.rewards = [];
    this.boards = [new_trade_board(screen, 0), new_trade_board(screen, 1)];
    this.middle = new_trade_middle(screen);
    this.words = screen.layer();
    for side in 0..this.boards.len() {
        this.boards[side].board_write(screen, this.words);
    }
    this.shades = values.shades.map(|part| new_trade_shade(screen, part));
    this.tick = 0;
    this.state = "opening";
    this.trade_draw(screen, values);
    screen.music(values.music);
    screen.fade_in(values.first_shade, values.fade);
}

fn update(screen) {
    let values = screen.values;
    this.tick += 1;
    switch this.state {
        "opening" => if !screen.is_fading {
            this.state = "trading";
        },
        "trading" => {
            for side in 0..this.sides.len() {
                this.side_update(screen, values, side);
            }
            this.sides_ask(values);
            if this.sides.some(|side| side.is_leaving) {
                screen.fade_out([0.0, 0.0, 0.0], values.fade);
                screen.silence(values.fade);
                this.state = "leaving";
            }
        }
        "leaving" => if !screen.is_fading {
            screen.open(values.title, screen.arguments);
            this.state = "gone";
        },
    }
    this.trade_draw(screen, values);
}

// The window has another shape.
fn fit(screen) {
    for side in 0..this.boards.len() {
        this.boards[side].board_fit(screen, this.words);
        let rows = this.boards[side].rows.len();
        if this.stocks[side] != () {
            for list in 0..this.entries[side].len() {
                let view = this.sides[side];
                let count = this.entries_of(screen, side, list).len();
                this.sides[side].first[list] = first_seen(view.first[list], view.chosen[list], count, rows);
            }
        }
        this.sides[side].is_stale = true;
    }
}

fn trade_draw(screen, values) {
    for side in 0..this.sides.len() {
        if this.sides[side].is_stale {
            this.sides[side].is_stale = false;
            this.rows_show(screen, values, side);
            this.boards[side].board_show(values, this.sides[side], this.offer_counts(side));
        }
        this.boards[side].board_draw(values, this.sides[side], this.guests(side), this.tick);
        this.shades[side].shade([0.0, 0.0, 0.0], this.sides[side].flip.to_float() / values.sides.flip);
    }
    this.middle.middle_draw(values, this.sides.map(|side| #{ offer: side.offer, answer: side.answer, blink: side.agreeing }), this.asking, this.tick);
}
