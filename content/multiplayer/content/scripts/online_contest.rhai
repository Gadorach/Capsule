// What a battle that counts for the server has of its own: two players, one on each side, who choose a force and a stage.
// In the functions that use it, `this` is the whole screen.

// The rules are the ones the server gives.
fn new_forces_setup(screen, players) {
    let contest = screen.arguments.contest;
    let seats = forces_seats(screen);
    for (player, rank) in players {
        seats[player.port].place = rank;
        seats[player.port].card = read_note(screen, player.get("note")).card;
    }
    let rules = #{
        energies: [contest.energy, contest.energy],
        time: contest.seconds,
        fills: false,
        // The first level is written as 1.
        level: contest.level + 1,
        rounds: 1,
    };
    forces_setup(rules, seats)
}

fn forces_asked() {
    ["force", "stage"]
}

// Whoever is called has to fight.
fn forces_leave(screen, sounds) {}

fn forces_votes() {
    let votes = this.stages.map(|stage| 0);
    for (player, port) in this.players {
        if player.kind == "joined" {
            votes[this.choices[port].stage ?? (votes.len() - 1)] += 1;
        }
    }
    votes
}
