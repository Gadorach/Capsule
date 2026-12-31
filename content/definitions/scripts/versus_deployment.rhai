// The battle the players of the versus have prepared.
// In these functions, `this` is the whole screen.

fn starting_update(screen, values) {
    this.setup_keep();
    let opening = #{
        plan: this.versus_plan(screen, values),
        number: this.setup.battles,
        names: this.force_names(screen),
        next: values.battle,
        arguments: #{ setup: this.setup },
    };
    this.leaves(screen, values.fade, #{ screen: values.opening, arguments: opening });
}

// Keeps what the players have chosen for the next time.
fn setup_keep() {
    this.setup.has_fought = true;
    this.setup.battles += 1;
    for player in 0..4 {
        let one = this.players[player];
        this.setup.closed[player] = one.kind == "closed";
        this.setup.places[player] = one.place;
        if one.kind == "joined" {
            let choice = this.choices[player];
            this.setup.players[player] = #{ name: choice.name, file: choice.file, force: choice.force };
        }
    }
}

// What the forces of the players are called, by controller.
fn force_names(screen) {
    let random = screen.translate(screen.definitions("tables").random_force.rows[0].text);
    let names = [];
    for (choice, player) in this.choices {
        let force = if choice.force == () { () } else { this.brought[choice.file].forces[choice.force] };
        names.push(if force == () { random } else { force.name });
    }
    names
}

// The battle: each side has the borgs of its places, and the views follow the places.
fn versus_plan(screen, values) {
    let tables = screen.definitions("tables");
    let stage = this.versus_stage(screen);
    let time = this.versus_seconds(values);
    let ending = #{ time_out: "draw" };
    if time > 0 {
        ending.time = time * values.ticks_by_second;
    }
    let joined = this.players.filter(|player| player.kind == "joined").map(|player| player.place);
    let has_quarters = joined.len() > values.bands;
    let teams = [];
    for side in 0..2 {
        let has_player = joined.some(|place| place % 2 == side);
        teams.push(#{ commanders: [], has_energy: true, only_players_cost: has_player, outlives_squads: has_player });
    }
    let starts = new_battle_starts(screen, stage);
    for player in 0..4 {
        let one = this.players[player];
        if one.kind == "closed" {
            continue;
        }
        let side = one.place % 2;
        let commander = #{
            squad: this.versus_squad(screen, values, player),
            start: starts.next_start(side),
        };
        if one.kind == "joined" {
            commander += #{ is_player: true, port: player };
        } else {
            commander += #{ commander: battle_commander(player), skill: values.skill };
        }
        let own = one.place;
        if has_quarters {
            commander.view = own;
        } else if one.kind == "joined" {
            commander.view = joined.filter(|place| place < own).len();
        }
        teams[side].commanders.push(commander);
    }
    #{
        stage: stage_at(screen, stage, tables.versus_times.rows[stage].time),
        // The last of the lists of every stage is for the versus.
        obstacles: 3,
        teams: teams,
        ending: ending,
    }
}

// The number of the stage the players asked for the most. The last one of the list stands for any of the others.
fn versus_stage(screen) {
    let most = 0;
    for votes in this.votes {
        most = max(most, votes);
    }
    let votes = this.votes;
    let last = this.stages.len() - 1;
    let wanted = [];
    for stage in 0..votes.len() {
        if votes[stage] == most {
            wanted.push(stage);
        }
    }
    if wanted.len() > 1 && last in wanted {
        wanted.pop();
    }
    let stage = wanted[screen.random(wanted.len())];
    if stage == last {
        stage = screen.random(last);
    }
    this.stages[stage]
}

// The borgs of a player that the energy of its side pays for.
fn versus_squad(screen, values, player) {
    let choice = this.choices[player];
    let one = this.players[player];
    let energy = this.rules.energies[one.place % 2];
    let share = values.forces.shares[one.kind];
    let units = if choice.force == () {
        drawn_squad(screen, this.brought.map(|file| file.owned), energy, share, values.forces.most_units)
    } else {
        this.brought[choice.file].forces[choice.force].units.extract(0, this.choice_paid(values, player))
    };
    units.map(|unit| #{ borg: unit.borg, colour: unit.colour, level: unit.level })
}
