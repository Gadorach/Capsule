// What each side of the trade offers, and whether its player agrees.
// In these functions, `this` is the whole screen and `side` the position of a side.

fn side_offer(screen, values, side) {
    let settings = values.sides;
    let port = this.ports[this.sides[side].port];
    let is_other_ready = this.sides[1 - side].is_ready;
    switch this.sides[side].step {
        "arriving" => {
            this.sides[side].flip += 1;
            if this.sides[side].flip >= settings.flip {
                this.sides[side].list = settings.offer;
                this.sides[side].shows = "offer";
                this.sides[side].has_codes = false;
                this.sides[side].first[settings.offer] = 0;
                this.sides[side].step = "opening";
                this.sides[side].is_stale = true;
            }
        }
        "opening" => {
            this.sides[side].flip -= 1;
            if this.sides[side].flip <= 0 {
                this.sides[side].is_ready = true;
                this.sides[side].offer = 0;
                this.sides[side].step = "waiting";
                this.offer_starts(values, side);
            }
        }
        "waiting" => {
            this.sides[side].message = "wait";
            if this.offer_starts(values, side) {
                return;
            }
            if port.pressed("cancel") {
                this.offer_ends(screen, values, side);
            } else {
                this.offer_reads(screen, values, side, port);
            }
        }
        "resting" => {
            this.sides[side].wait -= 1;
            if this.sides[side].wait < 0 {
                this.sides[side].step = "answering";
            }
        }
        "answering" if is_other_ready => this.offer_answers(screen, values, side, port),
        "agreeing" if is_other_ready => {
            this.sides[side].agreeing -= 1;
            if this.sides[side].agreeing <= 0 {
                this.sides[side].agreeing = settings.agreed;
                this.sides[side].has_agreed = true;
                this.sides[side].message = "agreed";
                this.sides[side].step = "agreed";
            }
        }
        "agreed" if port.pressed("cancel") => {
            this.sides[side].agreeing = 0;
            this.sides[side].has_agreed = false;
            this.sides[side].message = "question";
            this.sides[side].step = "answering";
            screen.sound(values.sounds.cancel);
        }
        "agreed" if is_other_ready => if this.sides[1 - side].has_agreed {
            this.sides[side].answer = 0;
            this.side_becomes(side, "trading");
        },
        // The other player offers something else.
        _ => {
            this.sides[side].message = "wait";
            this.sides[side].answer = 0;
            this.sides[side].has_agreed = false;
            this.sides[side].first[settings.offer] = 0;
            this.sides[side].step = "waiting";
            this.sides[side].is_stale = true;
        }
    }
}

// Asks the player once both offer something, and tells whether they do. The first answer shown is no.
fn offer_starts(values, side) {
    if !this.sides[1 - side].is_ready {
        return false;
    }
    this.sides[side].step = "resting";
    this.sides[side].wait = values.sides.question;
    this.sides[side].answer = 2;
    this.sides[side].agreeing = 0;
    true
}

// The player goes back to the lists.
fn offer_ends(screen, values, side) {
    this.sides[side].is_ready = false;
    this.sides[side].answer = 0;
    this.sides[side].offer = ();
    this.sides[side].state = "listing";
    this.side_flips(side, "listing", 0, 0);
    screen.sound(values.sounds.cancel);
}

fn offer_answers(screen, values, side, port) {
    let answer = this.sides[side].answer;
    if port.pressed("confirm") && answer == 1 {
        this.sides[side].step = "agreeing";
        this.sides[side].agreeing = values.sides.agreeing;
        screen.sound(values.sounds.accept);
    } else if port.pressed("confirm") || port.pressed("cancel") {
        this.offer_ends(screen, values, side);
    } else if port.pressed("right") && answer == 1 || port.pressed("left") && answer == 2 {
        this.sides[side].answer = 3 - answer;
        screen.sound(values.sounds.move);
    } else {
        this.offer_reads(screen, values, side, port);
    }
}

// The player reads what is offered, a row at a time.
fn offer_reads(screen, values, side, port) {
    if port.pressed("extra") {
        this.side_turns_information(screen, side);
        return;
    }
    let settings = values.sides;
    let last = this.picked(side).len() - settings.offered_rows;
    if last <= 0 {
        return;
    }
    let first = this.sides[side].first[settings.offer];
    if port.repeated("down") {
        first = if first < last { first + 1 } else { 0 };
    } else if port.repeated("up") {
        first = if first > 0 { first - 1 } else { last };
    } else {
        return;
    }
    this.sides[side].first[settings.offer] = first;
    this.sides[side].is_stale = true;
    screen.sound(values.sounds.move);
}

// Both players are asked together, some ticks after both offer something.
fn sides_ask(values) {
    if this.sides.some(|side| side.answer == 0) {
        this.asking = 0;
        return;
    }
    this.asking += 1;
    if this.asking == values.board.answer.delay {
        for side in 0..this.sides.len() {
            this.sides[side].message = "question";
        }
    }
}
