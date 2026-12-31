// The exchange, once both players agree: the first side does it for both.
// In these functions but the last ones, `this` is the whole screen and `side` the position of a side.

fn side_trade(screen, values, side) {
    switch this.sides[side].step {
        "arriving" => if side == 0 {
            this.trade_starts(screen, values);
        },
        "completing" => {
            let rewards = this.stocks[side].stock_completes(screen);
            this.sides[side].step = "completed";
            if !rewards.is_empty() {
                this.trade_keeps(screen, side);
                screen.visit(values.rewards, #{ rewards: rewards });
            }
        }
        "completed" => {
            this.sides[side].step = "done";
            if side == 0 {
                this.sides[1].step = "completing";
            }
        }
        "done" => if this.sides[1 - side].step == "done" {
            this.trade_says("over", "over");
        },
        "over" => {
            let port = this.ports[this.sides[side].port];
            if ["confirm", "cancel", "start"].some(|button| port.pressed(button)) {
                for other in 0..this.sides.len() {
                    this.sides[other].box = ();
                    this.sides[other].offer = ();
                    this.side_becomes(other, "waiting");
                }
            }
        }
    }
}

// Exchanges what both offer, unless one of them has no room for it.
fn trade_starts(screen, values) {
    let limits = stock_limits(screen);
    let counts = [this.offer_counts(0), this.offer_counts(1)];
    let problems = [];
    for side in 0..this.sides.len() {
        problems.push(this.stocks[side].stock_problem(limits, counts[side], counts[1 - side]));
    }
    for side in 0..this.sides.len() {
        this.sides[side].has_agreed = false;
        this.sides[side].message = "trading";
    }
    if problems.some(|problem| problem != ()) {
        let words = problems.map(|problem| if problem == () { "stopped" } else { problem });
        this.trade_says(words[0], words[1]);
        return;
    }
    let given = [];
    for side in 0..this.sides.len() {
        given.push(this.stocks[side].stock_gives(this.picked(side)));
    }
    for side in 0..this.sides.len() {
        this.stocks[side].stock_takes(screen, given[1 - side]);
        // The lists have changed.
        this.entries[side] = [(), (), ()];
    }
    for side in 0..this.sides.len() {
        this.trade_keeps(screen, side);
    }
    this.sides[0].step = "completing";
}

fn trade_keeps(screen, side) {
    let save = screen.saves[side];
    save.keep("campaign", this.stocks[side]);
    save.save();
}

// Tells both players how it ends.
fn trade_says(first, second) {
    for (words, side) in [first, second] {
        this.sides[side].message = words;
        this.sides[side].step = "over";
    }
}

// Why a player, who is `this`, cannot give some things for others, or nothing.
fn stock_problem(limits, given, received) {
    let has_borgs = this.owned.len() + this.stored.len() - given.borgs + received.borgs > limits.box + limits.warehouse;
    let has_crystals = this.crystals.len() - given.crystals + received.crystals > limits.crystals;
    if has_borgs && has_crystals {
        "full"
    } else if has_borgs {
        "borgs_full"
    } else if has_crystals {
        "crystals_full"
    }
}

// Takes what a player, who is `this`, offers.
fn stock_gives(picks) {
    let given = [];
    let places = #{ owned: [], stored: [], crystals: [] };
    for pick in picks {
        given.push(this[pick.kind][pick.position] + #{ kind: pick.kind });
        places[pick.kind].push(pick.position);
    }
    // From the last one, so that those before it stay at their positions.
    for kind in places.keys() {
        let positions = places[kind];
        positions.sort();
        positions.reverse();
        for position in positions {
            this[kind].remove(position);
        }
    }
    given
}

// Gives things to a player, who is `this`. The borgs keep what they have learnt.
fn stock_takes(screen, given) {
    for thing in given {
        if thing.kind == "crystals" {
            this.stock_receive_part(screen, thing);
        } else {
            this.stock_receive(screen, thing);
        }
    }
}

// Completes the borgs a player, who is `this`, has every part of, and tells which ones.
fn stock_completes(screen) {
    let completed = [];
    while this.stock_takes_borgs(screen) {
        let combined = this.campaign_complete_borg(screen);
        if combined == () {
            break;
        }
        this.campaign_combine(screen, combined);
        completed.push(combined);
    }
    completed
}
