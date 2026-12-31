// What each side of the trade does: its player opens a save, goes through three lists and picks things.
// In these functions, `this` is the whole screen and `side` the position of a side.

fn new_trade_side(port) {
    #{
        port: port,
        state: "waiting",
        step: "arriving",
        wait: 0,
        // Ticks its shade has come for, and what is there once it goes.
        flip: 0,
        next: (),
        // Whether it shows nothing, a list or what it offers.
        shows: "nothing",
        list: 0,
        // What the last column tells, and whether the parts have their code instead of their name.
        information: 0,
        has_codes: false,
        // The first row that is shown and the chosen one of each list.
        first: [],
        chosen: [],
        // What it offers, by list and position. A place that is empty is filled first.
        picks: [],
        pulse: 0,
        // Ticks its boxes have been open for, or nothing, and what they say.
        box: (),
        offer: (),
        message: (),
        // Whether it waits for the other one, its answer from 1 to 2, the ticks its answer blinks for, and whether it is yes.
        is_ready: false,
        answer: 0,
        agreeing: 0,
        has_agreed: false,
        is_leaving: false,
        // Whether its rows have to be written again.
        is_stale: true,
    }
}

fn side_update(screen, values, side) {
    for box in ["box", "offer"] {
        if this.sides[side][box] != () {
            this.sides[side][box] += 1;
        }
    }
    switch this.sides[side].state {
        "waiting" => this.side_wait(screen, values, side),
        "loading" => this.side_load(screen, values, side),
        "listing" => this.side_list(screen, values, side),
        "offering" => this.side_offer(screen, values, side),
        "trading" => this.side_trade(screen, values, side),
    }
}

fn side_becomes(side, state) {
    this.sides[side].state = state;
    this.sides[side].step = "arriving";
}

// Nobody has opened a save on this side yet.
fn side_wait(screen, values, side) {
    switch this.sides[side].step {
        "arriving" => {
            let kept = new_trade_side(this.sides[side].port);
            kept.step = "resting";
            kept.wait = values.sides.wait - 1;
            kept.box = 0;
            kept.message = "load";
            this.sides[side] = kept;
        }
        "resting" => {
            this.sides[side].wait -= 1;
            if this.sides[side].wait <= 0 {
                this.sides[side].step = "listening";
            }
        }
        "listening" => for number in this.guests(side) {
            if this.ports[number].pressed("confirm") {
                this.sides[side].port = number;
                this.side_becomes(side, "loading");
                screen.sound(values.sounds.accept);
                return;
            }
            if this.ports[number].pressed("cancel") {
                this.sides[side].is_leaving = true;
                screen.sound(values.sounds.cancel);
                return;
            }
        },
    }
}

// Numbers of the controllers that can take a side: the first one belongs to its player.
fn guests(side) {
    let first = this.sides[0].port;
    if side == 0 {
        return [first];
    }
    let guests = [];
    for number in 0..this.ports.len() {
        if number != first && this.ports[number].is_there {
            guests.push(number);
        }
    }
    guests
}

// Reads what the player owns. A save that does not exist yet starts like a campaign.
fn side_load(screen, values, side) {
    let save = screen.saves[side];
    let kept = save.saved("campaign");
    if kept == () {
        kept = new_campaign(screen, screen.definitions("screens")[values.campaign].values.rules, 0, ());
        kept.is_begun = false;
        save.keep("campaign", kept);
        save.save();
    } else {
        kept.stock_complete(screen);
    }
    this.stocks[side] = kept;
    this.entries[side] = [(), (), ()];
    this.sides[side].box = ();
    this.sides[side].message = ();
    this.sides[side].first = [0, 0, 0, 0];
    this.sides[side].chosen = [0, 0, 0, 0];
    this.sides[side].picks = [];
    this.sides[side].picks.pad(values.sides.most, ());
    this.sides[side].shows = "list";
    this.sides[side].is_stale = true;
    this.side_becomes(side, "listing");
    this.sides[side].step = "choosing";
}

fn side_list(screen, values, side) {
    this.sides[side].pulse = (this.sides[side].pulse + 1) % values.rows.beat;
    switch this.sides[side].step {
        "choosing" => this.side_choose(screen, values, side),
        "closing" => {
            this.sides[side].flip += 1;
            if this.sides[side].flip >= values.sides.flip {
                let next = this.sides[side].next;
                this.sides[side].list = next.list;
                this.sides[side].information = next.information;
                this.sides[side].shows = if next.state == "listing" { "list" } else { "nothing" };
                this.sides[side].has_codes = false;
                this.sides[side].step = "opening";
                this.sides[side].is_stale = true;
            }
        }
        "opening" => {
            this.sides[side].flip -= 1;
            if this.sides[side].flip <= 0 {
                if this.sides[side].next.state == "listing" {
                    this.sides[side].step = "choosing";
                } else {
                    this.side_becomes(side, "waiting");
                }
            }
        }
    }
}

// Hides the side, which then shows another list, or waits for another player.
fn side_flips(side, state, list, information) {
    this.sides[side].step = "closing";
    this.sides[side].flip = 0;
    this.sides[side].next = #{ state: state, list: list, information: information };
}

fn side_choose(screen, values, side) {
    let sounds = values.sounds;
    let port = this.ports[this.sides[side].port];
    let list = this.sides[side].list;
    let count = values.sides.lists.len();
    if port.pressed("start") {
        if this.picked(0).is_empty() && this.picked(1).is_empty() {
            screen.sound(sounds.refuse);
            return;
        }
        this.side_becomes(side, "offering");
        this.sides[side].flip = 0;
        screen.sound(sounds.accept);
    } else if port.pressed("confirm") {
        this.sides[side].pulse = 0;
        let is_picked = this.side_picks(screen, values, side);
        this.sides[side].is_stale = is_picked;
        screen.sound(if is_picked { sounds.accept } else { sounds.refuse });
    } else if port.pressed("cancel") {
        this.side_flips(side, "waiting", 0, 0);
        screen.sound(sounds.cancel);
    } else if port.pressed("next") || port.pressed("previous") {
        let step = if port.pressed("next") { 1 } else { count - 1 };
        this.side_flips(side, "listing", (list + step) % count, this.sides[side].information);
        screen.sound(sounds.move);
    } else if port.pressed("extra") {
        this.side_turns_information(screen, side);
    } else if port.pressed("other") {
        this.sides[side].has_codes = !this.sides[side].has_codes;
        this.sides[side].is_stale = true;
        screen.sound(sounds.move);
    } else {
        this.side_moves(screen, values, side, list_way(port));
    }
}

fn side_turns_information(screen, side) {
    this.sides[side].information = 1 - this.sides[side].information;
    this.sides[side].is_stale = true;
    screen.sound(screen.values.sounds.move);
}

fn side_moves(screen, values, side, way) {
    let list = this.sides[side].list;
    let count = this.entries_of(screen, side, list).len();
    let first = this.sides[side].first[list];
    let chosen = this.sides[side].chosen[list];
    if way == () || count < 2 {
        return;
    }
    let moved = list_moved(way, first, chosen, count, this.boards[side].rows.len());
    if moved.first == first && moved.chosen == chosen {
        return;
    }
    this.sides[side].first[list] = moved.first;
    this.sides[side].chosen[list] = moved.chosen;
    this.sides[side].pulse = 0;
    this.sides[side].is_stale = true;
    screen.sound(values.sounds.move);
}
