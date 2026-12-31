// What a battle changes in a run, and the screen that comes after it.
// In the functions that change it, `this` is the run.

// Positions of the players who fight, in the order of their views: those of a match, or all who still had a borg when
// the battle began.
fn players_there() {
    if "there" in this {
        return this.there;
    }
    let there = [];
    for (player, position) in this.players {
        if !player.squad.is_empty() {
            there.push(position);
        }
    }
    there
}

// Remembers the borgs that each player has defeated in this tick.
fn run_counts_defeats(screen) {
    let there = this.players_there();
    for seat in screen.battle.seats {
        if seat.is_player {
            let player = there[seat.position];
            this.players[player].defeated += defeated_by(screen, seat.unit).map(|unit| unit.borg);
        }
    }
}

// Adds what each player has gained in the battle.
fn run_counts_points(screen) {
    let tables = screen.definitions("tables");
    let there = this.players_there();
    let sums = results_sums(screen.battle, tables, tables.battle_results.score);
    for seat in screen.battle.seats {
        if seat.is_player {
            this.players[there[seat.position]].points += sums[seat.unit].total;
        }
    }
}

// The borgs that were defeated leave the squads.
fn run_counts_losses(screen) {
    let there = this.players_there();
    for seat in screen.battle.seats {
        if seat.is_player {
            let player = there[seat.position];
            let parted = squad_parted(screen, seat.unit, this.players[player].squad);
            this.players[player].lost += parted.lost;
            this.players[player].squad = parted.left;
        }
    }
}

// The borgs of a squad that are left after a battle, and those that were defeated.
fn squad_parted(screen, unit, squad) {
    let parted = #{ left: [], lost: [] };
    for (health, position) in screen.battle.units[unit].squad_health {
        if health == 0.0 {
            parted.lost.push(squad[position]);
        } else {
            parted.left.push(squad[position]);
        }
    }
    parted
}

// What a battle that is over leads to. `is_won` tells whether the players have won it. `this` is the screen.
fn battle_ends(screen, is_won) {
    if is_won {
        this.run.run_wins(screen);
    } else {
        this.run.run_ends(screen);
    }
}

// The players go on, with something new when the mode gives it.
fn run_wins(screen) {
    let rules = mode_rules(screen, this.mode);
    this.round += 1;
    if !rules.comes_back {
        this.run_counts_losses(screen);
        if this.players.all(|player| player.squad.is_empty()) {
            this.run_ends(screen);
            return;
        }
    }
    if "reward" in rules {
        let run = this;
        this.offers = this.players.map(|player| mode_offers(screen, rules.reward, run.round, player));
    }
    mode_run_kept(screen, this);
    let next = run_goes_on(screen, this);
    screen.open(next.screen, next.arguments);
}

fn run_ends(screen) {
    let is_best = mode_run_ended(screen, this);
    screen.open(mode_common(screen).screens.end, #{ run: this, is_best: is_best });
}
