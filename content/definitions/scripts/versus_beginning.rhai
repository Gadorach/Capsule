// How the versus begins.

// What the players have chosen, which stays from a battle to the next one.
fn new_versus_setup(screen, values) {
    let names = screen.definitions("tables").versus_names.rows;
    let players = [];
    for player in 0..4 {
        players.push(#{ name: player_name(screen, names, player), file: 0, force: 0 });
    }
    #{
        has_fought: false,
        // Battles the players have started.
        battles: 0,
        // Names of what is kept under the files that are loaded, and the last names of the players.
        files: [],
        names: [],
        players: players,
        joined: [false, false, false, false],
        closed: [false, false, false, false],
        places: [0, 1, 2, 3],
        rules: values.rules.first,
    }
}

// The first page. In this function, `this` is the whole screen.
fn versus_opens(screen, values) {
    this.page = "opening";
}

// Somebody holds a controller, which is seen from then on. In this function, `this` is the whole screen.
fn versus_meets(screen, player) {
    this.players[player].is_seen = true;
}
