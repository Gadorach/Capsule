// The bracket of a tournament: its teams, those that are left in each round, and the winners of the round under way.
// A team has a name, a squad, the borg that shows it, and either a commander or the position of its player in the run.

fn new_bracket(screen, run) {
    let settings = mode_rules(screen, run.mode).bracket;
    let teams = [];
    for seat in 0..settings.teams {
        teams.push(());
    }
    for (player, position) in run.players {
        teams[settings.seats[position]] = #{
            name: player.name,
            player: position,
            commander: (),
            squad: player.squad,
            shown: player.squad[0].borg,
        };
    }
    // The commanders have as much energy as the strongest of the players.
    let energy = settings.least;
    for player in run.players {
        energy = max(energy, squad_energy(screen, player.squad));
    }
    let commanders = settings.commanders;
    for seat in 0..teams.len() {
        if teams[seat] == () {
            let commander = commanders.remove(screen.random(commanders.len()));
            let squad = commander_squad(screen, commander, settings.dearest, energy, settings.level.from.to_int());
            teams[seat] = #{
                name: screen.translate(screen.definitions("commanders")[commander].name).to_upper(),
                player: (),
                commander: commander,
                squad: squad,
                shown: squad[0].borg,
            };
        }
    }
    let seats = [];
    for seat in 0..teams.len() {
        seats.push(seat);
    }
    #{ teams: teams, rounds: [seats], winners: no_winners(seats.len() / 2) }
}

fn no_winners(count) {
    let winners = [];
    for number in 0..count {
        winners.push(());
    }
    winners
}

// The teams of a match of the round under way.
fn match_teams(bracket, number) {
    bracket.rounds[bracket.rounds.len() - 1].extract(number * 2, 2)
}

// The next match of the round where a player fights, or nothing.
fn next_match(bracket) {
    for (winner, number) in bracket.winners {
        if winner == () && match_teams(bracket, number).some(|team| bracket.teams[team].player != ()) {
            return number;
        }
    }
}

// The team of a player that is still there in the last round, or nothing.
fn player_left(bracket) {
    for team in bracket.rounds[bracket.rounds.len() - 1] {
        if bracket.teams[team].player != () {
            return team;
        }
    }
}

// Ends the round once the players have fought. The other rounds are over too when no player is left.
fn bracket_goes_on(screen, settings) {
    while this.winners.len() > 0 && next_match(this) == () {
        for number in 0..this.winners.len() {
            if this.winners[number] == () {
                this.match_is_drawn(screen, settings, number);
            }
        }
        let winners = this.winners;
        this.rounds.push(winners);
        this.winners = no_winners(winners.len() / 2);
        // The commanders train from one round to the next one.
        let level = mode_ramp(settings.level, this.rounds.len() - 1);
        for team in winners {
            if this.teams[team].player == () {
                this.teams[team].squad = this.teams[team].squad.map(|unit| unit + #{ level: level });
            }
        }
    }
}

// Luck and the energy of both teams decide the match of two commanders, and the winner loses some of its borgs.
fn match_is_drawn(screen, settings, number) {
    let teams = match_teams(this, number);
    let energies = [];
    for team in teams {
        energies.push(squad_energy(screen, this.teams[team].squad));
    }
    let winner = teams[if screen.random(energies[0] + energies[1]) < energies[0] { 0 } else { 1 }];
    let squad = this.teams[winner].squad;
    let share = settings.losses[0] + screen.random(settings.losses[1] - settings.losses[0]);
    let left = squad_energy(screen, squad) * (100 - share) / 100;
    while squad.len() > 1 && squad_energy(screen, squad) > left {
        squad.remove(screen.random(squad.len()));
    }
    this.teams[winner].squad = squad;
    this.winners[number] = winner;
}

// The battle of the next match, whose players see it each from their own side.
fn match_plan(screen, run) {
    let settings = mode_rules(screen, run.mode).bracket;
    let bracket = run.bracket;
    let starts = new_battle_starts(screen, run.stage);
    let teams = [];
    let there = 0;
    for (team, side) in match_teams(bracket, next_match(bracket)) {
        let known = bracket.teams[team];
        let commander = #{ squad: known.squad, start: starts.next_start(side) };
        if known.player == () {
            commander += #{ commander: known.commander, skill: mode_ramp(settings.skill, run.round) };
        } else {
            commander += #{ is_player: true, port: run.players[known.player].port, view: there };
            there += 1;
        }
        teams.push(#{ commanders: [commander], has_energy: true });
    }
    battle_of_mode(screen, run, teams, #{})
}

// Positions of the players of the next match, in the order of their views.
fn match_players(bracket) {
    let there = [];
    for team in match_teams(bracket, next_match(bracket)) {
        let player = bracket.teams[team].player;
        if player != () {
            there.push(player);
        }
    }
    there
}

// What the end of a match changes in a run: the winner goes on with the borgs it has left, and the other one is out.
// `side` is the one that wins. `this` is the run.
fn match_ends(screen, side) {
    let number = next_match(this.bracket);
    let teams = match_teams(this.bracket, number);
    for seat in screen.battle.seats {
        let own = screen.battle.units[seat.unit].team;
        let parted = squad_parted(screen, seat.unit, this.bracket.teams[teams[own]].squad);
        // Someone who wins by leaving nobody keeps a borg to go on with.
        if parted.left.is_empty() && own == side {
            parted.left.push(parted.lost.pop());
        }
        this.bracket.teams[teams[own]].squad = parted.left;
        let player = this.bracket.teams[teams[own]].player;
        if player != () {
            this.players[player].squad = parted.left;
            this.players[player].lost += parted.lost;
        }
    }
    this.bracket.winners[number] = teams[side];
    let settings = mode_rules(screen, this.mode).bracket;
    this.bracket.bracket_goes_on(screen, settings);
    this.round = best_round(this.bracket);
}

// The last round a player has come to.
fn best_round(bracket) {
    let best = 0;
    for (seats, round) in bracket.rounds {
        if seats.some(|team| bracket.teams[team].player != ()) {
            best = round;
        }
    }
    best
}

// Takes the place of what the battles of the other modes lead to. `this` is the screen.
fn battle_ends(screen, is_won) {
    let winner = screen.battle.winner;
    let units = screen.battle.units;
    // Those who leave a battle lose it, the second team when it is the one of the player.
    let side = if winner != () && !this.lead.is_given_up {
        winner
    } else if screen.battle.seats.some(|seat| seat.is_player && units[seat.unit].team == 0) {
        1
    } else {
        0
    };
    this.run.match_ends(screen, side);
    screen.open(mode_rules(screen, this.run.mode).camp, #{ run: this.run });
}
