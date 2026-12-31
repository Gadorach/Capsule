// How the players of a party prepare a battle of a versus, whose rules come from their room.
// In the functions that use it, `this` is the whole screen. A place is even on the first side and odd on the other one, the last
// two being under the first two.

// What the room gives to the first battle.
fn new_forces_setup(screen, players) {
    let notes = players.map(|player| #{ port: player.port, note: read_note(screen, player.get("note")) });
    let rules = if notes.is_empty() { read_note(screen, ()).rules } else { notes[0].note.rules };
    let sides = party_sides(notes, screen.definitions("tables").online.games[rules.game]);
    let seats = forces_seats(screen);
    for (indices, side) in sides {
        for (index, rank) in indices {
            let one = notes[index];
            if one.port < seats.len() {
                seats[one.port].place = side + rank * 2;
                seats[one.port].card = one.note.card;
            }
        }
    }
    forces_setup(rules, seats)
}

// The seats of a versus before anybody has one, by controller.
fn forces_seats(screen) {
    let seats = [];
    for port in 0..screen.values.seats {
        seats.push(#{ owner: "", place: (), card: (), force: 0, stage: (), name: "" });
    }
    seats
}

fn forces_setup(rules, seats) {
    #{
        rules: rules,
        // Battles that have started, how many there are, and those that each side has won.
        battles: 0,
        rounds: rules.rounds,
        wins: [0, 0],
        has_fought: false,
        players: seats,
        joined: seats.map(|seat| false),
        closed: seats.map(|seat| false),
        places: seats.map(|seat| 0),
    }
}

// Follows who is there: whoever comes takes a place of the machine, and brings the forces of their save.
fn forces_meet(screen) {
    let has_changed = this.brought[0] == () && !this.players.some(|player| player.kind != "away");
    for port in 0..this.players.len() {
        let controls = screen.port(port);
        let is_there = controls.is_there;
        let owner = if is_there { controls.name } else { "" };
        if is_there == (this.players[port].kind == "joined") && owner == this.players[port].owner {
            continue;
        }
        has_changed = true;
        this.players[port].owner = owner;
        this.players[port].is_ready = false;
        this.players[port].kind = if is_there { "joined" } else { "away" };
        if !is_there {
            continue;
        }
        let kept = this.setup.players[port];
        this.brought[port] = brought_file(screen, brought_campaign(screen, port));
        let count = this.brought[port].forces.len();
        this.players[port].card = kept.card ?? read_note(screen, ()).card;
        this.choices[port].name = told_name(screen, "", port);
        this.choices[port].force = if kept.owner == owner {
            if kept.force != () && kept.force < count { kept.force }
        } else if count > 0 {
            0
        };
        this.choices[port].stage = kept.stage;
        this.choices[port].row = 0;
    }
    if has_changed {
        this.forces_places();
        let files = this.brought.filter(|file| file != ());
        this.stages = versus_stages(files, screen.definitions("tables").versus_stages.rows);
    }
}

// Gives a place to everybody, the machine having those that are free when the rules say so, and one of an empty side anyway.
fn forces_places() {
    let taken = [];
    let count = this.players.len();
    for port in 0..count {
        let wanted = this.setup.players[port].place;
        let is_free = this.players[port].kind == "joined" && wanted != () && !(wanted in taken);
        this.players[port].place = if is_free { wanted };
        if is_free {
            taken.push(wanted);
        }
    }
    for player in ["joined", "away"] {
        for port in 0..count {
            let is_waiting = this.players[port].place == () && (this.players[port].kind == "joined") == (player == "joined");
            if !is_waiting {
                continue;
            }
            for place in 0..count {
                if !(place in taken) {
                    this.players[port].place = place;
                    taken.push(place);
                    break;
                }
            }
        }
    }
    for port in 0..count {
        if this.players[port].kind != "joined" {
            this.players[port].kind = if this.rules.fills { "computer" } else { "closed" };
            this.choices[port] = #{ name: this.board.words.computer, file: 0, force: (), stage: (), row: 0 };
        }
    }
    for side in 0..2 {
        if this.players.some(|player| player.place % 2 == side && player.kind != "closed") {
            continue;
        }
        let port = this.players.index_of(|player| player.place == side);
        this.players[port].kind = "computer";
    }
}

// What each player chooses, the room having chosen the rest.
fn forces_asked() {
    ["force"]
}

// How many there are of what a player chooses.
fn forces_count(asked, port) {
    // The last stage stands for the luck.
    if asked == "stage" { this.stages.len() - 1 } else { this.brought[port].forces.len() }
}

// The choice after another one, or before it. The luck, which is nothing, comes after the last one.
fn choice_after(chosen, step, count) {
    let next = ((chosen ?? count) + step + count + 1) % (count + 1);
    if next < count { next }
}

// Everybody goes back to the room with the first of the party.
fn forces_leave(screen, sounds) {
    screen.sound(sounds.cancel);
    screen.quit();
}

// Every player changes what they have chosen, and tells when it is right.
fn forces_choose(screen, sounds) {
    let first = this.players.index_of(|player| player.kind == "joined");
    let asked = this.forces_asked();
    for port in 0..this.players.len() {
        if this.players[port].kind != "joined" {
            continue;
        }
        let controls = screen.port(port);
        let is_ready = this.players[port].is_ready;
        let step = if controls.repeated("right") { 1 } else if controls.repeated("left") { -1 } else { 0 };
        let climb = if controls.repeated("down") { 1 } else if controls.repeated("up") { -1 } else { 0 };
        let row = this.choices[port].row;
        if climb != 0 && !is_ready && asked.len() > 1 {
            this.choices[port].row = (row + climb + asked.len()) % asked.len();
            screen.sound(sounds.move);
        } else if step != 0 && !is_ready {
            let one = asked[row];
            this.choices[port][one] = choice_after(this.choices[port][one], step, this.forces_count(one, port));
            screen.sound(sounds.move);
        } else if accepts(controls) && !is_ready {
            this.players[port].is_ready = true;
            screen.sound(sounds.accept);
        } else if controls.pressed("cancel") {
            if is_ready {
                this.players[port].is_ready = false;
                screen.sound(sounds.cancel);
            } else if port == first {
                this.forces_leave(screen, sounds);
            }
        }
    }
}

// How many players want each stage.
fn forces_votes() {
    let stage = this.rules.stage;
    this.stages.map(|known| if known == stage { 1 } else { 0 })
}

fn forces_start(screen, values) {
    this.votes = this.forces_votes();
    this.setup.battles += 1;
    for (player, port) in this.players {
        this.setup.places[port] = player.place;
        this.setup.closed[port] = player.kind == "closed";
        this.setup.joined[port] = player.kind == "joined";
        this.setup.players[port] = #{
            owner: player.owner,
            place: if player.kind == "joined" { player.place },
            card: player.card,
            force: this.choices[port].force,
            stage: this.choices[port].stage,
            name: this.choices[port].name,
        };
    }
    this.setup.has_fought = true;
    this.next = #{
        screen: values.opening,
        arguments: #{
            plan: this.versus_plan(screen, values),
            number: this.setup.battles,
            names: this.force_names(screen),
            next: values.battle,
            arguments: #{ setup: this.setup },
        },
    };
    screen.fade_out([0.0, 0.0, 0.0], values.fade);
    screen.silence(values.fade);
}

fn versus_seconds(values) {
    this.rules.time
}

// The borgs that the energy of the side pays for, at the level of the rules when there is one.
// Some are drawn when no force is chosen, or when nothing of it is paid for: the machine has those of every player.
fn versus_squad(screen, values, port) {
    let choice = this.choices[port];
    let player = this.players[port];
    let energy = this.rules.energies[player.place % 2];
    let share = values.forces.shares[player.kind];
    let force = if choice.force != () { this.brought[port].forces[choice.force].units } else { [] };
    let units = force.extract(0, brought_paid(force, energy, share));
    if units.is_empty() {
        let files = if player.kind == "joined" { [this.brought[port]] } else { this.brought.filter(|file| file != ()) };
        units = drawn_squad(screen, files.map(|file| file.owned), energy, share, values.forces.most_units);
    }
    let level = this.rules.level;
    // The first level is written as 1.
    units.map(|unit| #{ borg: unit.borg, colour: unit.colour, level: if level == () { unit.level } else { level - 1 } })
}

// Tells the board what has changed.
fn forces_show(screen, values) {
    let seconds = max(this.left, 0) / values.ticks_by_second;
    let shown = [this.players, this.choices, seconds];
    if this.shown == shown {
        return;
    }
    this.shown = shown;
    let words = this.board.words;
    let borgs = screen.definitions("borgs");
    let asks_stage = "stage" in this.forces_asked();
    let sides = [];
    for (tint, side) in this.look.sides[1] {
        let picks = [];
        for place in [side, side + 2] {
            let port = this.players.index_of(|player| player.place == place);
            let player = this.players[port];
            if player.kind == "closed" {
                continue;
            }
            let is_player = player.kind == "joined";
            let choice = this.choices[port];
            let units = [];
            let name = words.random_force;
            let paid = 0;
            if is_player && choice.force != () {
                let force = this.brought[port].forces[choice.force];
                name = if force.name == "" { force.number.to_string() } else { force.name };
                paid = brought_paid(force.units, this.rules.energies[side], values.forces.shares.joined);
                units = force.units.map(|unit| borgs[unit.borg].get("icon"));
            }
            let line = if player.is_ready { words.ready } else { "" };
            let stage = if choice.stage != () { this.stages[choice.stage] };
            picks.push(#{
                row: choice.row,
                stage: if asks_stage { #{ number: stage } },
                who: new_card(choice.name, line, if is_player { player.card }, if player.is_ready { "sun" } else { tint.tint }),
                force: name,
                is_player: is_player,
                is_ready: player.is_ready,
                units: units,
                paid: paid,
            });
        }
        sides.push(#{ words: words[tint.words], tint: tint.tint, energy: this.rules.energies[side].to_string(), picks: picks, wins: this.setup.wins[side] });
    }
    this.board.board_titles(words.your_force, "");
    this.board.aside = filled(words.starts_in, seconds.to_string());
    this.board.facts = #{ sides: sides };
    let told = [];
    if this.setup.rounds > 1 {
        let round = min(this.setup.battles + 1, this.setup.rounds);
        told.push(filled(filled(words.battle_count, round.to_string()), this.setup.rounds.to_string()) + `  ${this.setup.wins[0]} - ${this.setup.wins[1]}`);
    }
    this.board.board_tells(told);
    this.board.is_stale = true;
}
